// Response shapes for the API client. They mirror the JSON builders in backend-rs/src/dto.rs and
// the route modules. Keep them in step with the backend: the contract suite is the check.

/** A paginated list: the page in `data`, and the full count from X-Total-Count. */
export interface Paged<T> {
  data: T[];
  total: number;
}

export interface ApiUser {
  id: string;
  email: string;
  first_name: string;
  last_name: string;
  role: string;
  organisation_id: string | null;
  created_at?: string | null;
  is_active?: boolean;
}

export interface ApiProject {
  id: string;
  name: string;
  description: string | null;
  project_number: string | null;
  status: string;
  client_name: string | null;
  client_id: string | null;
  country_code: string | null;
  start_date: string | null;
  end_date: string | null;
  budget: number | null;
  created_at: string | null;
  updated_at: string | null;
  is_archived: boolean;
}

export interface ApiStatusBreakdown {
  draft: number;
  active: number;
  completed: number;
}

export interface ApiCostMonth {
  month: string;
  actual: number;
  budget: number;
}

export interface ApiStats {
  total_projects: number;
  active_projects: number;
  total_budget: number;
  recent_activity_count: number;
  pending_approvals: number;
  team_members: number;
  status_breakdown: ApiStatusBreakdown;
  cost_breakdown: ApiCostMonth[];
  trade_breakdown: { name: string; value: number; color: string }[];
  project_progress: { name: string; completed: number; total: number }[];
}

export interface ApiMaterial {
  id: string;
  name: string;
  category: string | null;
  unit: string | null;
  unit_cost: number | null;
  supplier: string | null;
  supplier_id: string | null;
  grade: string | null;
  carbon_footprint: number | null;
  availability: string | null;
}

/** Task status values the schedule screen understands. */
export type ApiTaskStatus = 'not_started' | 'in_progress' | 'completed' | 'delayed';

export interface ApiTask {
  id: string;
  name: string;
  start_date: string | null;
  end_date: string | null;
  duration: number | null;
  progress: number;
  status: ApiTaskStatus;
  dependencies: string[];
  assignee: string | null;
  assignee_id: string | null;
}

export interface ApiEstimateItem {
  id: string;
  description: string;
  quantity: number;
  unit: string | null;
  rate: number;
  amount: number;
  category: string | null;
}

export interface ApiComment {
  id: number;
  project_id: string;
  user_id: string | null;
  parent_id: number | null;
  content: string;
  created_at: string;
  updated_at: string;
  is_edited: boolean;
}

export interface ApiAttachment {
  id: string;
  filename: string;
  original_filename: string;
  file_size: number;
  mime_type: string | null;
  description: string | null;
  uploaded_by: string | null;
  created_at: string;
}

export interface ApiVersion {
  id: string;
  project_id: string;
  version_number: number;
  data: Record<string, unknown>;
  created_at: string;
}

/** A line on a purchase order or bill of materials. Fields are optional because they are free text. */
export interface ProcurementLine {
  description?: string;
  quantity?: number;
  unit?: string;
  unit_price?: number;
  total?: number;
}

export interface ApiPurchaseOrder {
  id: string;
  po_number: string;
  project_id: string;
  supplier_name: string;
  supplier_id: string | null;
  status: string;
  total_value: number;
  line_items: ProcurementLine[];
  created_at: string;
}

export interface ApiBom {
  id: string;
  title: string;
  project_id: string;
  line_items: ProcurementLine[];
  total_value: number;
  created_at: string;
}

export interface ApiDesign {
  id: string;
  project_id: string;
  name: string;
  type: string;
  status: string;
  parameters: Record<string, unknown>;
  score: number | null;
  cost_estimate: number | null;
  structural_rating: number | null;
  compliance_status: string | null;
  drawing_data: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
}

export interface ApiDesignAlternative {
  id: string;
  design_id: string;
  name: string;
  variant: string | null;
  parameters: Record<string, unknown>;
  score: number | null;
  cost_estimate: number | null;
  structural_rating: number | null;
  compliance_status: string | null;
  is_selected: boolean;
  created_at: string;
}

export interface ApiReport {
  id: string;
  title: string;
  report_type: string;
  status: string;
  format: string;
  project_id: string | null;
  project_name?: string;
  content?: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface ApiSensor {
  id: string;
  label: string;
  unit: string;
  project_id: string | null;
  warning_high: number | null;
  critical_high: number | null;
  warning_low: number | null;
  critical_low: number | null;
  is_active: boolean;
  created_at: string | null;
}

/** A project as returned by POST /api/projects/from-template, with what the template created. */
export interface ApiCreatedFromTemplate extends ApiProject {
  design_template: string | null;
  tasks_created: number;
  estimate_items_created: number;
}

export interface ApiReportSection {
  section_id: string;
  title: string;
  order: number;
  required: boolean;
}

export interface ApiReportTemplate {
  template_id: string;
  name: string;
  report_type: string;
  version: string;
  sections: ApiReportSection[];
}

export interface ApiReading {
  id: number;
  value: number;
  recorded_at: string;
  alert_level?: 'normal' | 'warning' | 'critical';
}

export interface ApiNotification {
  id: number;
  user_id: string;
  project_id: string | null;
  notification_type: string;
  title: string;
  content: string | null;
  entity_type: string | null;
  entity_id: string | null;
  sender_id: string | null;
  is_read: boolean;
  read_at: string | null;
  created_at: string;
}

export interface ApiTemplate {
  id: string;
  slug: string | null;
  name: string;
  sector: string | null;
  category: string | null;
  description: string | null;
  design_template: string | null;
  payload: Record<string, unknown>;
  task_count: number;
  estimate_count: number;
  is_system: boolean;
  created_at: string;
  updated_at: string;
}

export interface ApiParty {
  id: string;
  name: string;
  contact_name: string | null;
  email: string | null;
  phone: string | null;
  address: string | null;
  notes: string | null;
  category: string | null;
  payment_terms: string | null;
  is_archived: boolean;
  created_at: string;
  updated_at: string;
}

export interface ApiActivity {
  id: string;
  action: string;
  entity_type: string | null;
  entity_id: string | null;
  user_id: string | null;
  old_values: unknown;
  new_values: unknown;
  created_at: string | null;
  ip_address: string | null;
}

export interface ApiAnomalyResult {
  anomalies: { item_id: string; direction: 'high' | 'low'; baseline_mean: number; baseline_std: number }[];
  normal_items: { item_id: string }[];
  anomaly_count: number;
  ai_insights: string | null;
}

export interface ApiComplianceResult {
  design_type: string;
  total_checks: number;
  passed: number;
  warnings: number;
  failures: number;
  compliance_score: number;
  overall: 'pass' | 'warning' | 'fail';
  results: {
    code: string;
    name: string;
    standard: string;
    severity: 'pass' | 'warning' | 'fail';
    message: string;
    value: unknown;
    limit: unknown;
  }[];
}
