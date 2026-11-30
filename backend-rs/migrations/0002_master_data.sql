-- Master data: clients, suppliers and project templates, plus the foreign keys that use them.
-- The old free-text columns (projects.client_name, materials.supplier, purchase_orders.supplier_name,
-- schedule_tasks.assignee) stay as a display fallback. Idempotent.

CREATE TABLE IF NOT EXISTS clients (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation_id UUID REFERENCES organisations(id) ON DELETE CASCADE NOT NULL,
    name VARCHAR(255) NOT NULL,
    contact_name VARCHAR(255),
    email VARCHAR(255),
    phone VARCHAR(50),
    address TEXT,
    notes TEXT,
    is_archived BOOLEAN DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_clients_org_name ON clients (organisation_id, lower(name));

CREATE TABLE IF NOT EXISTS suppliers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation_id UUID REFERENCES organisations(id) ON DELETE CASCADE NOT NULL,
    name VARCHAR(255) NOT NULL,
    contact_name VARCHAR(255),
    email VARCHAR(255),
    phone VARCHAR(50),
    address TEXT,
    category VARCHAR(100),
    payment_terms VARCHAR(100),
    notes TEXT,
    is_archived BOOLEAN DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_suppliers_org_name ON suppliers (organisation_id, lower(name));

-- organisation_id is NULL for the built-in (system) templates, which are read-only.
CREATE TABLE IF NOT EXISTS project_templates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation_id UUID REFERENCES organisations(id) ON DELETE CASCADE,
    slug VARCHAR(100),
    name VARCHAR(255) NOT NULL,
    sector VARCHAR(100) NOT NULL DEFAULT 'General',
    category VARCHAR(100),
    description TEXT,
    design_template VARCHAR(100),
    payload JSONB NOT NULL DEFAULT '{}',
    is_system BOOLEAN NOT NULL DEFAULT FALSE,
    is_archived BOOLEAN DEFAULT FALSE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_project_templates_slug ON project_templates (slug) WHERE slug IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_project_templates_org ON project_templates (organisation_id);

ALTER TABLE projects ADD COLUMN IF NOT EXISTS client_id UUID REFERENCES clients(id) ON DELETE SET NULL;
ALTER TABLE materials ADD COLUMN IF NOT EXISTS supplier_id UUID REFERENCES suppliers(id) ON DELETE SET NULL;
ALTER TABLE purchase_orders ADD COLUMN IF NOT EXISTS supplier_id UUID REFERENCES suppliers(id) ON DELETE SET NULL;
ALTER TABLE schedule_tasks ADD COLUMN IF NOT EXISTS assignee_id UUID REFERENCES users(id) ON DELETE SET NULL;
ALTER TABLE projects ADD COLUMN IF NOT EXISTS template_id UUID REFERENCES project_templates(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_projects_client ON projects (client_id);
CREATE INDEX IF NOT EXISTS idx_materials_supplier ON materials (supplier_id);
CREATE INDEX IF NOT EXISTS idx_purchase_orders_supplier ON purchase_orders (supplier_id);

-- ---------------------------------------------------------------------------
-- Backfill: one client / supplier per distinct existing name, per organisation.
-- ---------------------------------------------------------------------------

INSERT INTO clients (organisation_id, name)
SELECT DISTINCT ON (organisation_id, lower(btrim(client_name)))
       organisation_id, btrim(client_name)
FROM projects
WHERE client_name IS NOT NULL AND btrim(client_name) <> ''
ORDER BY organisation_id, lower(btrim(client_name)), created_at
ON CONFLICT DO NOTHING;

UPDATE projects p
SET client_id = c.id
FROM clients c
WHERE p.client_id IS NULL
  AND p.client_name IS NOT NULL
  AND c.organisation_id = p.organisation_id
  AND lower(c.name) = lower(btrim(p.client_name));

INSERT INTO suppliers (organisation_id, name)
SELECT organisation_id, name FROM (
    SELECT organisation_id, btrim(supplier) AS name FROM materials
    WHERE supplier IS NOT NULL AND btrim(supplier) <> '' AND lower(btrim(supplier)) <> 'unknown'
    UNION
    SELECT organisation_id, btrim(supplier_name) AS name FROM purchase_orders
    WHERE supplier_name IS NOT NULL AND btrim(supplier_name) <> ''
) names
WHERE name <> ''
ORDER BY organisation_id, name
ON CONFLICT DO NOTHING;

UPDATE materials m
SET supplier_id = s.id
FROM suppliers s
WHERE m.supplier_id IS NULL
  AND m.supplier IS NOT NULL
  AND s.organisation_id = m.organisation_id
  AND lower(s.name) = lower(btrim(m.supplier));

UPDATE purchase_orders po
SET supplier_id = s.id
FROM suppliers s
WHERE po.supplier_id IS NULL
  AND s.organisation_id = po.organisation_id
  AND lower(s.name) = lower(btrim(po.supplier_name));
