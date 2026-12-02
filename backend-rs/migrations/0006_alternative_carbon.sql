-- Saved design alternatives keep their embodied carbon, so per-project carbon can be summed and
-- compared without regenerating the designs.
ALTER TABLE design_alternatives ADD COLUMN IF NOT EXISTS carbon_kg NUMERIC(15,2);
