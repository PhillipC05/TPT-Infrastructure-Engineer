"""
Tests for parametric design generation: the template list, the generate endpoint, the shape of the
geometry it returns, and saving a generated design to a project through the existing designs API.
"""
import httpx
import pytest

from client_factory import make_client


@pytest.fixture
def client():
    c = make_client()
    yield c
    c.close()


@pytest.fixture
def auth(client: httpx.Client) -> dict:
    client.post("/auth/register", json={
        "email": "gen@tpt.local",
        "password": "SecurePass123!",
        "first_name": "Gen",
        "last_name": "Tester",
        "organisation_name": "Generation Ltd",
    })
    resp = client.post("/auth/login", data={"username": "gen@tpt.local", "password": "SecurePass123!"})
    return {"Authorization": f"Bearer {resp.json()['access_token']}"}


def generate(client, auth, template, parameters=None):
    return client.post("/api/designs/generate", json={"template": template, "parameters": parameters or {}}, headers=auth)


class TestTemplates:
    def test_lists_the_generable_templates_with_forms(self, client, auth):
        resp = client.get("/api/designs/templates", headers=auth)
        assert resp.status_code == 200
        templates = {t["id"]: t for t in resp.json()}
        assert {"retaining_wall", "strip_foundation", "box_culvert", "road_cross_section", "stormwater_pipe", "detention_pond"} <= set(templates)
        for t in templates.values():
            assert t["parameters"], t["id"]
            assert all({"id", "name", "type", "value"} <= set(p) for p in t["parameters"])

    def test_requires_auth(self, client):
        assert client.get("/api/designs/templates").status_code == 401
        assert client.post("/api/designs/generate", json={"template": "retaining_wall"}).status_code == 401

    def test_form_defaults_always_generate(self, client, auth):
        for t in client.get("/api/designs/templates", headers=auth).json():
            defaults = {p["id"]: p["value"] for p in t["parameters"]}
            assert generate(client, auth, t["id"], defaults).status_code == 200, t["id"]


class TestGenerate:
    def test_retaining_wall_returns_three_complete_alternatives(self, client, auth):
        resp = generate(client, auth, "retaining_wall", {"height": 3.0, "length": 20})
        assert resp.status_code == 200, resp.text
        body = resp.json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        assert body["disclaimer"] and body["assumptions"]
        for alt in body["alternatives"]:
            geo = alt["geometry"]
            assert geo["section2d"] and geo["plan2d"] and geo["model3d"]
            assert alt["cost_estimate"] > 0 and alt["carbon_kg"] > 0
            assert alt["cost_breakdown"]
            assert 1 <= alt["structural_rating"] <= 10
            assert alt["compliance"]["total_checks"] >= 6
            assert alt["compliance"]["overall"] in {"pass", "warning", "fail"}

    def test_geometry_lies_inside_its_bounds(self, client, auth):
        alt = generate(client, auth, "retaining_wall", {"height": 4}).json()["alternatives"][1]
        geo = alt["geometry"]
        lo, hi = geo["section_bounds"]["min"], geo["section_bounds"]["max"]
        for shape in geo["section2d"]:
            for x, y in shape.get("points", []):
                assert lo[0] - 1e-6 <= x <= hi[0] + 1e-6 and lo[1] - 1e-6 <= y <= hi[1] + 1e-6

    def test_solids_are_extruded_profiles_with_length(self, client, auth):
        alt = generate(client, auth, "box_culvert", {"length": 12}).json()["alternatives"][0]
        solids = alt["geometry"]["model3d"]
        concrete = [s for s in solids if s["material"] == "concrete"]
        assert len(concrete) == 1 and concrete[0]["holes"], "the barrel has an opening"
        assert all(s["kind"] == "prism" and s["length"] == 12 for s in solids)

    def test_more_stable_options_cost_more(self, client, auth):
        alts = generate(client, auth, "retaining_wall", {"height": 3}).json()["alternatives"]
        costs = [a["cost_estimate"] for a in alts]
        factors = [a["analysis"]["overturning_factor"] for a in alts]
        assert costs == sorted(costs)
        assert factors == sorted(factors)

    def test_only_a_passing_option_is_recommended(self, client, auth):
        for params in ({"height": 3}, {"height": 6, "soil_type": "clay"}):
            body = generate(client, auth, "retaining_wall", params).json()
            recommended = [a for a in body["alternatives"] if a["recommended"]]
            assert all(a["compliance"]["overall"] != "fail" for a in recommended)
            assert body["no_compliant_alternative"] == (not recommended)

    def test_foundation_width_satisfies_bearing(self, client, auth):
        body = generate(client, auth, "strip_foundation", {"load_kn_per_m": 200, "bearing_capacity_kpa": 100}).json()
        for alt in body["alternatives"]:
            assert 200 / alt["parameters"]["width"] <= 100 + 1e-6

    def test_unsupported_wall_type_is_refused(self, client, auth):
        resp = generate(client, auth, "retaining_wall", {"material": "bamboo"})
        assert resp.status_code == 422
        assert "engineer" in resp.text

    @pytest.mark.parametrize("template,params", [
        ("retaining_wall", {"height": 99}),
        ("retaining_wall", {"height": "tall"}),
        ("strip_foundation", {"load_kn_per_m": -5}),
        ("box_culvert", {"span": 0}),
        ("bridge", {}),
    ])
    def test_bad_input_is_422(self, client, auth, template, params):
        assert generate(client, auth, template, params).status_code == 422

    def test_missing_template_is_422(self, client, auth):
        resp = client.post("/api/designs/generate", json={"parameters": {}}, headers=auth)
        assert resp.status_code == 422


class TestInfrastructureGeneration:
    @pytest.mark.parametrize("template", ["road_cross_section", "stormwater_pipe", "detention_pond"])
    def test_returns_three_alternatives_with_geometry_and_cost(self, client, auth, template):
        body = generate(client, auth, template).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            geo = alt["geometry"]
            assert geo["section2d"] and geo["plan2d"] and geo["model3d"], template
            assert alt["cost_estimate"] > 0 and alt["carbon_kg"] > 0
            assert alt["compliance"]["total_checks"] >= 3

    def test_pipe_is_sized_to_the_flow(self, client, auth):
        body = generate(client, auth, "stormwater_pipe", {"design_flow_l_s": 150, "slope_percent": 1.0}).json()
        assert body["alternatives"][0]["parameters"]["bore_mm"] == 450
        for alt in body["alternatives"]:
            assert alt["analysis"]["design_flow_percent_full"] <= 80.0 + 1e-6

    def test_pipe_manholes_are_costed(self, client, auth):
        alt = generate(client, auth, "stormwater_pipe", {"length": 250}).json()["alternatives"][0]
        assert alt["quantities"]["manholes"] == 4
        assert any(line["item"].startswith("Manholes") for line in alt["cost_breakdown"])

    def test_pond_refused_when_no_detention_is_needed(self, client, auth):
        resp = generate(client, auth, "detention_pond", {"impervious_pct": 0, "pre_development_c": 0.5})
        assert resp.status_code == 422
        assert "no detention is needed" in resp.text

    def test_road_with_narrow_lanes_fails_the_lane_rule(self, client, auth):
        alt = generate(client, auth, "road_cross_section", {"carriageway_width": 5, "lanes": 2}).json()["alternatives"][0]
        lane = next(r for r in alt["compliance"]["results"] if r["code"] == "RD-L1")
        assert lane["severity"] == "fail"

    @pytest.mark.parametrize("template,params", [
        ("road_cross_section", {"lanes": 9}),
        ("stormwater_pipe", {"design_flow_l_s": 0}),
        ("detention_pond", {"catchment_ha": 0}),
    ])
    def test_bad_input_is_422(self, client, auth, template, params):
        assert generate(client, auth, template, params).status_code == 422


class TestSaving:
    def test_a_generated_design_saves_and_reloads_with_its_geometry(self, client, auth):
        project = client.post("/api/projects", json={"name": "Wall Project"}, headers=auth).json()
        body = generate(client, auth, "retaining_wall", {"height": 3}).json()
        chosen = next(a for a in body["alternatives"] if a["recommended"])

        created = client.post(f"/api/projects/{project['id']}/designs", json={
            "name": "Garden wall",
            "type": "retaining_wall",
            "parameters": chosen["parameters"],
            "status": "draft",
            "cost_estimate": chosen["cost_estimate"],
            "structural_rating": chosen["structural_rating"],
            "drawing_data": {"generated": True, "geometry": chosen["geometry"],
                             "quantities": chosen["quantities"], "compliance": chosen["compliance"]},
        }, headers=auth)
        assert created.status_code == 201, created.text
        design_id = created.json()["id"]

        for alt in body["alternatives"]:
            resp = client.post(f"/api/projects/{project['id']}/designs/{design_id}/alternatives", json={
                "name": alt["name"], "variant": alt["variant"], "parameters": alt["parameters"],
                "cost_estimate": alt["cost_estimate"], "structural_rating": alt["structural_rating"],
            }, headers=auth)
            assert resp.status_code == 201, resp.text

        listed = client.get(f"/api/projects/{project['id']}/designs", headers=auth).json()
        saved = next(d for d in listed if d["id"] == design_id)
        assert saved["drawing_data"]["geometry"]["section2d"] == chosen["geometry"]["section2d"]
        alternatives = client.get(f"/api/projects/{project['id']}/designs/{design_id}/alternatives", headers=auth).json()
        assert len(alternatives) == 3


class TestNewDesignTypes:
    NEW = ["culvert_pipe", "pump_station", "swale", "carpark"]

    def test_the_new_designs_are_listed_with_forms(self, client, auth):
        templates = {t["id"]: t for t in client.get("/api/designs/templates", headers=auth).json()}
        assert set(self.NEW) <= set(templates)
        for name in self.NEW:
            assert templates[name]["parameters"], name

    @pytest.mark.parametrize("template", ["culvert_pipe", "pump_station", "swale", "carpark"])
    def test_returns_three_alternatives_with_geometry_cost_and_checks(self, client, auth, template):
        body = generate(client, auth, template).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            geo = alt["geometry"]
            assert geo["section2d"] and geo["plan2d"] and geo["model3d"], template
            assert alt["cost_estimate"] > 0
            # Swales have no embodied carbon factor for earthworks or turf, so zero is allowed.
            assert alt["carbon_kg"] > 0 or template == "swale"
            assert alt["compliance"]["total_checks"] >= 3

    def test_culvert_bore_is_the_smallest_that_carries_the_flow(self, client, auth):
        alt = generate(client, auth, "culvert_pipe", {"design_flow_m3s": 2.0}).json()["alternatives"][0]
        assert alt["parameters"]["diameter_mm"] >= 600
        capacity = next(r for r in alt["compliance"]["results"] if r["code"] == "CULV-CAP")
        assert capacity["severity"] == "pass"

    def test_culvert_flow_beyond_the_largest_bore_is_not_recommended(self, client, auth):
        body = generate(client, auth, "culvert_pipe", {"design_flow_m3s": 40.0}).json()
        assert body["no_compliant_alternative"] is True

    def test_pump_station_starts_within_the_limit(self, client, auth):
        alt = generate(client, auth, "pump_station", {"inflow_l_s": 10}).json()["alternatives"][0]
        assert alt["analysis"]["starts_per_hour"] <= 6.0 + 1e-6

    def test_pump_well_too_shallow_for_its_active_depth_is_422(self, client, auth):
        resp = generate(client, auth, "pump_station", {"active_depth_m": 3.0, "well_depth_m": 3.2})
        assert resp.status_code == 422

    def test_swale_velocity_passes_the_vegetation_limit(self, client, auth):
        body = generate(client, auth, "swale").json()
        for alt in body["alternatives"]:
            vel = next(r for r in alt["compliance"]["results"] if r["code"] == "SW-V")
            assert vel["severity"] == "pass", alt["variant"]

    def test_weak_subgrade_fails_the_carpark_and_nothing_is_recommended(self, client, auth):
        body = generate(client, auth, "carpark", {"subgrade_cbr": 2.0}).json()
        for alt in body["alternatives"]:
            cbr = next(r for r in alt["compliance"]["results"] if r["code"] == "CP-CBR")
            assert cbr["severity"] == "fail"
        assert body["no_compliant_alternative"] is True

    @pytest.mark.parametrize("template,params", [
        ("culvert_pipe", {"design_flow_m3s": 0}),
        ("pump_station", {"inflow_l_s": 0}),
        ("swale", {"catchment_ha": 0}),
        ("carpark", {"bays": 2}),
    ])
    def test_bad_input_is_422(self, client, auth, template, params):
        assert generate(client, auth, template, params).status_code == 422


class TestSegmentalBlockWall:
    def test_block_wall_returns_three_alternatives_priced_as_concrete(self, client, auth):
        body = generate(client, auth, "retaining_wall", {"material": "block", "height": 2.0}).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            assert alt["quantities"]["concrete_m3"] > 0
            assert alt["quantities"]["gabion_fill_m3"] == 0
            assert alt["parameters"]["material"] == "block"

    def test_unknown_wall_type_is_refused(self, client, auth):
        assert generate(client, auth, "retaining_wall", {"material": "bamboo"}).status_code == 422

    def test_stone_wall_is_refused_only_for_unknown_types(self, client, auth):
        assert generate(client, auth, "retaining_wall", {"material": "stone"}).status_code == 200

    def test_crib_wall_is_priced_as_fill_not_concrete(self, client, auth):
        alt = generate(client, auth, "retaining_wall", {"material": "crib", "height": 2.0}).json()["alternatives"][0]
        assert alt["quantities"]["drainage_aggregate_m3"] > 0
        assert alt["quantities"]["concrete_m3"] == 0


class TestCantileverWalls:
    @pytest.mark.parametrize("material", ["timber", "sheet_pile"])
    def test_cantilever_walls_are_designed_not_refused(self, client, auth, material):
        body = generate(client, auth, "retaining_wall", {"material": material, "height": 2.5}).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            assert alt["parameters"]["embedment_depth"] > 0
            bending = next(r for r in alt["compliance"]["results"] if r["code"] == "CANT-B1")
            assert bending["severity"] in ("pass", "fail")

    def test_timber_poles_carry_timber_and_sheet_piles_carry_steel(self, client, auth):
        timber = generate(client, auth, "retaining_wall", {"material": "timber"}).json()["alternatives"][0]
        steel = generate(client, auth, "retaining_wall", {"material": "sheet_pile"}).json()["alternatives"][0]
        assert timber["quantities"]["timber_m3"] > 0 and timber["quantities"]["sheet_steel_kg"] == 0
        assert steel["quantities"]["sheet_steel_kg"] > 0 and steel["quantities"]["timber_m3"] == 0


class TestMoreWallTypes:
    @pytest.mark.parametrize("material", ["vinyl", "soldier_pile", "mse", "soil_nail", "counterfort"])
    def test_each_wall_type_returns_three_alternatives(self, client, auth, material):
        body = generate(client, auth, "retaining_wall", {"material": material, "height": 4.0}).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            assert alt["cost_estimate"] > 0
            assert alt["compliance"]["total_checks"] >= 3

    def test_unknown_wall_type_is_still_refused(self, client, auth):
        assert generate(client, auth, "retaining_wall", {"material": "bamboo"}).status_code == 422


class TestAnchoredSoldierWall:
    def test_three_alternatives_with_pile_and_anchor_checks(self, client, auth):
        body = generate(client, auth, "retaining_wall", {"material": "soldier_anchored", "height": 4.0}).json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
        for alt in body["alternatives"]:
            codes = {r["code"] for r in alt["compliance"]["results"]}
            assert {"ANC-P1", "ANC-A1"} <= codes
            assert alt["quantities"]["concrete_m3"] > 0



class TestComplianceRunsOnSave:
    """The server checks a design when it is saved. The client cannot set the result."""

    RULE_INPUTS = {"height": 3, "embedment_depth": 1, "overturning_ratio": 1.5,
                   "sliding_ratio": 1.5, "surcharge_kpa": 5}

    def project(self, client, auth):
        return client.post("/api/projects", json={"name": "Auto compliance"}, headers=auth).json()

    def test_a_generated_design_gets_the_servers_result_not_the_clients(self, client, auth):
        project = self.project(client, auth)
        body = generate(client, auth, "retaining_wall", {"height": 3}).json()
        chosen = body["alternatives"][0]
        truth = chosen["compliance"]["overall"]
        claim = "fail" if truth == "pass" else "pass"
        resp = client.post(f"/api/projects/{project['id']}/designs", json={
            "name": "Claimed", "type": "retaining_wall", "parameters": chosen["parameters"],
            "drawing_data": {"generated": True, "template": "retaining_wall",
                             "variant": chosen["variant"], "generation_inputs": {"height": 3},
                             "compliance": {"overall": claim}},
            "compliance_status": claim,
        }, headers=auth)
        assert resp.status_code == 201, resp.text
        assert resp.json()["compliance_status"] == truth

    def test_a_hand_entered_design_is_checked_from_its_parameters(self, client, auth):
        project = self.project(client, auth)
        expected = client.post("/api/compliance/check", json={
            "design_type": "retaining_wall", "params": self.RULE_INPUTS}, headers=auth).json()["overall"]
        resp = client.post(f"/api/projects/{project['id']}/designs", json={
            "name": "Hand", "type": "retaining_wall", "parameters": self.RULE_INPUTS}, headers=auth)
        assert resp.status_code == 201, resp.text
        assert resp.json()["compliance_status"] == expected

    def test_a_design_without_the_rule_inputs_is_not_checked(self, client, auth):
        project = self.project(client, auth)
        resp = client.post(f"/api/projects/{project['id']}/designs", json={
            "name": "Notes only", "type": "retaining_wall", "parameters": {"note": "later"},
            "compliance_status": "pass"}, headers=auth)
        assert resp.status_code == 201, resp.text
        assert resp.json()["compliance_status"] is None

    def test_an_update_rechecks_the_design(self, client, auth):
        project = self.project(client, auth)
        created = client.post(f"/api/projects/{project['id']}/designs", json={
            "name": "Changing", "type": "retaining_wall", "parameters": {"note": "later"}}, headers=auth).json()
        assert created["compliance_status"] is None
        resp = client.put(f"/api/projects/{project['id']}/designs/{created['id']}",
                          json={"parameters": self.RULE_INPUTS}, headers=auth)
        assert resp.status_code == 200, resp.text
        expected = client.post("/api/compliance/check", json={
            "design_type": "retaining_wall", "params": self.RULE_INPUTS}, headers=auth).json()["overall"]
        assert resp.json()["compliance_status"] == expected
        back = client.put(f"/api/projects/{project['id']}/designs/{created['id']}",
                          json={"parameters": {"note": "later"}}, headers=auth)
        assert back.json()["compliance_status"] is None
