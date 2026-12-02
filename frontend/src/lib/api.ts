import axios, { type AxiosInstance, type AxiosResponse } from 'axios';
import type { ApiActivity, ApiAnomalyResult, ApiAttachment, ApiBom, ApiComment, ApiComplianceResult, ApiDesign, ApiDesignAlternative, ApiEstimateItem, ApiMaterial, ApiNotification, ApiProject, ApiPurchaseOrder, ApiReading, ApiReport, ApiSensor, ApiStats, ApiTask, ApiVersion, ApiCreatedFromTemplate, ApiReportTemplate, Paged } from './apiTypes';

const API_URL = import.meta.env.VITE_API_URL ?? '';
const TOKEN_KEY = 'tpt_token';

/** The session token, or null when signed out. Used by the live project socket. */
export interface CarbonCostSummary {
  project_id: string;
  estimate: { total: number; by_category: { category: string; amount: number | null }[] };
  selected: { cost_estimate: number; carbon_kg: number };
  designs: {
    id: string;
    name: string;
    type: string;
    alternatives: {
      id: string;
      name: string;
      variant: string | null;
      cost_estimate: number | null;
      carbon_kg: number | null;
      compliance_status: string | null;
      is_selected: boolean;
    }[];
  }[];
  hints: string[];
}

export function storedToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

/** The WebSocket URL for a project. Follows the API base URL, or the page's own origin when none is set. */
export function projectSocketUrl(projectId: string): string {
  const base = API_URL || window.location.origin;
  const url = new URL(`/api/ws/projects/${encodeURIComponent(projectId)}`, base);
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  return url.toString();
}

export interface User {
  id: string;
  email: string;
  first_name: string;
  last_name: string;
  role: string;
  organisation_id: string | null;
}

export interface LoginCredentials {
  username: string;
  password: string;
}

export interface AuthResponse {
  access_token: string;
  token_type: string;
  user_id: string;
  role: string;
  name: string;
}

export interface Party {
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

export type PartyInput = Partial<Pick<Party, 'name' | 'contact_name' | 'email' | 'phone' | 'address' | 'notes' | 'category' | 'payment_terms'>> & {
  is_archived?: boolean;
};

export interface TeamMember extends User {
  is_active: boolean;
  created_at: string;
}

export interface TemplateTask {
  name: string;
  days: number;
  offset_days?: number;
  depends_on?: number[];
}

export interface TemplateEstimateItem {
  description: string;
  unit: string;
  quantity: number;
  rate: number;
  category?: string | null;
}

export interface TemplatePayload {
  duration_days?: number | null;
  contingency_pct?: number;
  tasks?: TemplateTask[];
  estimate_items?: TemplateEstimateItem[];
}

export interface ProjectTemplate {
  id: string;
  slug: string | null;
  name: string;
  sector: string;
  category: string | null;
  description: string | null;
  design_template: string | null;
  payload: TemplatePayload;
  task_count: number;
  estimate_count: number;
  is_system: boolean;
  created_at: string;
  updated_at: string;
}

export type Pt = [number, number];

export type Shape =
  | { kind: 'polygon'; points: Pt[]; material: string; label?: string }
  | { kind: 'line'; from: Pt; to: Pt; style: string }
  | { kind: 'dimension'; from: Pt; to: Pt; text: string; offset: number }
  | { kind: 'text'; at: Pt; text: string };

/** A profile (x, y) extruded along z. */
export interface Solid {
  kind: 'prism';
  profile: Pt[];
  holes?: Pt[][];
  z0: number;
  length: number;
  material: string;
  label?: string;
  opacity: number;
}

export interface Bounds {
  min: Pt;
  max: Pt;
}

export interface Geometry {
  section2d: Shape[];
  section_bounds: Bounds;
  plan2d: Shape[];
  plan_bounds: Bounds;
  model3d: Solid[];
}

export interface ComplianceCheck {
  code: string;
  name: string;
  standard: string;
  severity: 'pass' | 'warning' | 'fail';
  message: string;
  value: unknown;
  limit: unknown;
}

export interface ComplianceResult {
  total_checks: number;
  passed: number;
  warnings: number;
  failures: number;
  compliance_score: number;
  overall: 'pass' | 'warning' | 'fail';
  results: ComplianceCheck[];
}

export interface CostLine {
  item: string;
  quantity: number;
  unit: string;
  rate: number;
  amount: number;
}

/** What the viewer needs to draw a design, whether freshly generated or loaded from storage. */
export interface DesignView {
  geometry: Geometry;
  quantities?: Record<string, number>;
  cost_breakdown?: CostLine[];
  compliance?: ComplianceResult;
  analysis?: Record<string, unknown>;
  assumptions?: string[];
}

export interface GeneratedAlternative extends DesignView {
  id: string;
  name: string;
  variant: string;
  recommended: boolean;
  score: number;
  parameters: Record<string, unknown>;
  quantities: Record<string, number>;
  cost_estimate: number;
  cost_breakdown: CostLine[];
  carbon_kg: number;
  structural_rating: number | null;
  analysis: Record<string, unknown>;
  compliance: ComplianceResult;
}

export interface GenerationResult {
  template: string;
  alternatives: GeneratedAlternative[];
  no_compliant_alternative: boolean;
  assumptions: string[];
  disclaimer: string;
}

export interface DesignParameter {
  id: string;
  name: string;
  type: 'number' | 'select' | 'boolean';
  value: number | string | boolean;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  options?: string[];
}

export interface DesignTemplate {
  id: string;
  name: string;
  category: string;
  standard: string;
  parameters: DesignParameter[];
}

export interface ListParams {
  skip?: number;
  limit?: number;
  q?: string;
}

export interface FromTemplateInput {
  template_id: string;
  name: string;
  description?: string;
  project_number?: string;
  client_id?: string;
  client_name?: string;
  start_date?: string;
  budget?: number;
}

function listParams(p: object = {}): Record<string, unknown> {
  const params = p as ListParams & Record<string, unknown>;
  const out: Record<string, unknown> = { skip: params.skip ?? 0, limit: params.limit ?? 50 };
  for (const [key, value] of Object.entries(params)) {
    if (key === 'skip' || key === 'limit') continue;
    if (value !== undefined && value !== '' && value !== null) out[key] = value;
  }
  return out;
}

function createClient(): AxiosInstance {
  const client = axios.create({ baseURL: API_URL });

  client.interceptors.request.use((config) => {
    const token = localStorage.getItem(TOKEN_KEY);
    if (token) {
      config.headers.Authorization = `Bearer ${token}`;
    }
    return config;
  });

  client.interceptors.response.use(
    (response) => response,
    (error) => {
      if (error.response?.status === 401) {
        localStorage.removeItem(TOKEN_KEY);
        window.location.href = '/login';
      }
      return Promise.reject(error);
    }
  );

  return client;
}

const client = createClient();

function getTotal(response: AxiosResponse): number {
  return parseInt(response.headers['x-total-count'] ?? '0', 10);
}

export const api = {
  isAuthenticated(): boolean {
    return !!localStorage.getItem(TOKEN_KEY);
  },

  async register(data: {
    email: string;
    password: string;
    first_name: string;
    last_name: string;
    organisation_name?: string;
  }): Promise<User> {
    const { data: user } = await client.post<User>('/auth/register', data);
    return user;
  },

  async login(credentials: LoginCredentials): Promise<AuthResponse> {
    const params = new URLSearchParams();
    params.append('username', credentials.username);
    params.append('password', credentials.password);
    const { data } = await client.post<AuthResponse>('/auth/login', params, {
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    });
    localStorage.setItem(TOKEN_KEY, data.access_token);
    return data;
  },

  async logout(): Promise<void> {
    localStorage.removeItem(TOKEN_KEY);
  },

  async getCurrentUser(): Promise<User> {
    const { data } = await client.get<User>('/api/users/me');
    return data;
  },

  async updateCurrentUser(payload: Partial<User> & { current_password?: string; new_password?: string }): Promise<User> {
    const { data } = await client.patch<User>('/api/users/me', payload);
    return data;
  },

  async getProjects(skip = 0, limit = 50, q?: string): Promise<Paged<ApiProject>> {
    const response = await client.get('/api/projects', { params: { skip, limit, ...(q ? { q } : {}) } });
    return { data: response.data, total: getTotal(response) };
  },

  async getProject(id: string): Promise<ApiProject> {
    const { data } = await client.get(`/api/projects/${id}`);
    return data;
  },

  async createProject(payload: Record<string, unknown>): Promise<ApiProject> {
    const { data } = await client.post('/api/projects', payload);
    return data;
  },

  async updateProject(id: string, payload: Record<string, unknown>): Promise<ApiProject> {
    const { data } = await client.put(`/api/projects/${id}`, payload);
    return data;
  },

  async deleteProject(id: string): Promise<void> {
    await client.delete(`/api/projects/${id}`);
  },

  async getStats(): Promise<ApiStats> {
    const { data } = await client.get('/api/stats');
    return data;
  },

  async getActivityFeed(limit = 50): Promise<ApiActivity[]> {
    const response = await client.get('/api/activity', { params: { limit } });
    return response.data;
  },

  async getNotifications(skip = 0, limit = 50, unreadOnly = false): Promise<Paged<ApiNotification>> {
    const response = await client.get('/api/notifications', {
      params: { skip, limit, unread_only: unreadOnly },
    });
    return { data: response.data, total: getTotal(response) };
  },

  async markNotificationRead(id: number | string): Promise<void> {
    await client.post(`/api/notifications/${id}/read`);
  },

  async markAllNotificationsRead(): Promise<void> {
    await client.post('/api/notifications/mark-all-read');
  },

  async getMaterials(skip = 0, limit = 200, q?: string): Promise<Paged<ApiMaterial>> {
    const response = await client.get('/api/materials', { params: { skip, limit, ...(q ? { q } : {}) } });
    return { data: response.data, total: getTotal(response) };
  },

  /** Imports a CSV of estimate items into one project. Refused whole if any row is wrong. */
  async importEstimates(projectId: string, file: File): Promise<{ imported: number }> {
    const form = new FormData();
    form.append('file', file);
    const { data } = await client.post(`/api/projects/${projectId}/estimates/import`, form);
    return data;
  },

  /** Imports a CSV of schedule tasks into one project. Refused whole if any row is wrong. */
  async importTasks(projectId: string, file: File): Promise<{ imported: number }> {
    const form = new FormData();
    form.append('file', file);
    const { data } = await client.post(`/api/projects/${projectId}/tasks/import`, form);
    return data;
  },

  /** Imports a CSV of clients or suppliers. The server refuses the whole file if any row is wrong. */
  async importParties(kind: 'client' | 'supplier', file: File): Promise<{ imported: number }> {
    const form = new FormData();
    form.append('file', file);
    const path = kind === 'client' ? '/api/clients/import' : '/api/suppliers/import';
    const { data } = await client.post(path, form);
    return data;
  },

  /** Imports a CSV of materials. The server refuses the whole file if any row is wrong. */
  async importMaterials(file: File): Promise<{ imported: number }> {
    const form = new FormData();
    form.append('file', file);
    const { data } = await client.post('/api/materials/import', form);
    return data;
  },

  async createMaterial(payload: Record<string, unknown>): Promise<ApiMaterial> {
    const { data } = await client.post('/api/materials', payload);
    return data;
  },

  async getMaterial(id: string): Promise<ApiMaterial> {
    const { data } = await client.get(`/api/materials/${id}`);
    return data;
  },

  async updateMaterial(id: string, payload: Record<string, unknown>): Promise<ApiMaterial> {
    const { data } = await client.put(`/api/materials/${id}`, payload);
    return data;
  },

  async deleteMaterial(id: string): Promise<void> {
    await client.delete(`/api/materials/${id}`);
  },

  // ── Master data: clients and suppliers ────────────────────────────────────
  async getClients(params: ListParams & { archived?: boolean } = {}): Promise<{ data: Party[]; total: number }> {
    const response = await client.get('/api/clients', { params: listParams(params) });
    return { data: response.data, total: getTotal(response) };
  },
  async createClient(payload: PartyInput): Promise<Party> {
    const { data } = await client.post('/api/clients', payload);
    return data;
  },
  async updateClient(id: string, payload: PartyInput): Promise<Party> {
    const { data } = await client.put(`/api/clients/${id}`, payload);
    return data;
  },
  async deleteClient(id: string): Promise<void> {
    await client.delete(`/api/clients/${id}`);
  },

  async getSuppliers(params: ListParams & { archived?: boolean } = {}): Promise<{ data: Party[]; total: number }> {
    const response = await client.get('/api/suppliers', { params: listParams(params) });
    return { data: response.data, total: getTotal(response) };
  },
  async createSupplier(payload: PartyInput): Promise<Party> {
    const { data } = await client.post('/api/suppliers', payload);
    return data;
  },
  async updateSupplier(id: string, payload: PartyInput): Promise<Party> {
    const { data } = await client.put(`/api/suppliers/${id}`, payload);
    return data;
  },
  async deleteSupplier(id: string): Promise<void> {
    await client.delete(`/api/suppliers/${id}`);
  },

  // ── Team ──────────────────────────────────────────────────────────────────
  async getTeam(params: ListParams = {}): Promise<{ data: TeamMember[]; total: number }> {
    const response = await client.get('/api/users', { params: listParams({ limit: 200, ...params }) });
    return { data: response.data, total: getTotal(response) };
  },
  async updateTeamMember(id: string, payload: { role?: string; is_active?: boolean }): Promise<TeamMember> {
    const { data } = await client.patch(`/api/users/${id}`, payload);
    return data;
  },

  // ── Project templates ─────────────────────────────────────────────────────
  async getProjectTemplates(params: ListParams & { sector?: string } = {}): Promise<{ data: ProjectTemplate[]; total: number }> {
    const response = await client.get('/api/project-templates', { params: listParams({ limit: 500, ...params }) });
    return { data: response.data, total: getTotal(response) };
  },
  async createProjectTemplate(payload: Partial<ProjectTemplate> & { name: string }): Promise<ProjectTemplate> {
    const { data } = await client.post('/api/project-templates', payload);
    return data;
  },
  async updateProjectTemplate(id: string, payload: Partial<ProjectTemplate>): Promise<ProjectTemplate> {
    const { data } = await client.put(`/api/project-templates/${id}`, payload);
    return data;
  },
  async deleteProjectTemplate(id: string): Promise<void> {
    await client.delete(`/api/project-templates/${id}`);
  },
  async createProjectFromTemplate(payload: FromTemplateInput): Promise<ApiCreatedFromTemplate> {
    const { data } = await client.post('/api/projects/from-template', payload);
    return data;
  },
  async saveProjectAsTemplate(
    projectId: string,
    payload: { name: string; sector?: string; category?: string; description?: string },
  ): Promise<ProjectTemplate> {
    const { data } = await client.post(`/api/projects/${projectId}/save-as-template`, payload);
    return data;
  },

  async getProjectTasks(projectId: string): Promise<ApiTask[]> {
    const { data } = await client.get(`/api/projects/${projectId}/tasks`);
    return data;
  },

  async createProjectTask(projectId: string, payload: Record<string, unknown>): Promise<ApiTask> {
    const { data } = await client.post(`/api/projects/${projectId}/tasks`, payload);
    return data;
  },

  async updateProjectTask(projectId: string, taskId: string, payload: Record<string, unknown>): Promise<ApiTask> {
    const { data } = await client.put(`/api/projects/${projectId}/tasks/${taskId}`, payload);
    return data;
  },

  async deleteProjectTask(projectId: string, taskId: string): Promise<void> {
    await client.delete(`/api/projects/${projectId}/tasks/${taskId}`);
  },

  async getProjectEstimates(projectId: string): Promise<ApiEstimateItem[]> {
    const { data } = await client.get(`/api/projects/${projectId}/estimates`);
    return data;
  },

  async createEstimateItem(projectId: string, payload: Record<string, unknown>): Promise<ApiEstimateItem> {
    const { data } = await client.post(`/api/projects/${projectId}/estimates`, payload);
    return data;
  },

  async updateEstimateItem(projectId: string, itemId: string, payload: Record<string, unknown>): Promise<ApiEstimateItem> {
    const { data } = await client.put(`/api/projects/${projectId}/estimates/${itemId}`, payload);
    return data;
  },

  async deleteEstimateItem(projectId: string, itemId: string): Promise<void> {
    await client.delete(`/api/projects/${projectId}/estimates/${itemId}`);
  },

  async getProjectComments(projectId: string): Promise<ApiComment[]> {
    const { data } = await client.get(`/api/projects/${projectId}/comments`);
    return data;
  },

  async createProjectComment(projectId: string, content: string, parentId?: string): Promise<ApiComment> {
    const { data } = await client.post(`/api/projects/${projectId}/comments`, {
      content,
      parent_id: parentId,
    });
    return data;
  },

  async getProjectAttachments(projectId: string): Promise<ApiAttachment[]> {
    const { data } = await client.get(`/api/projects/${projectId}/attachments`);
    return data;
  },

  async uploadProjectAttachment(projectId: string, file: File, description?: string): Promise<ApiAttachment> {
    const formData = new FormData();
    formData.append('file', file);
    if (description) formData.append('description', description);
    const { data } = await client.post(`/api/projects/${projectId}/attachments`, formData, {
      headers: { 'Content-Type': 'multipart/form-data' },
    });
    return data;
  },

  async getProjectVersions(projectId: string): Promise<ApiVersion[]> {
    const { data } = await client.get(`/api/projects/${projectId}/versions`);
    return data;
  },

  async getPurchaseOrders(skip = 0, limit = 50): Promise<Paged<ApiPurchaseOrder>> {
    const response = await client.get('/api/procurement/purchase-orders', { params: { skip, limit } });
    return { data: response.data, total: getTotal(response) };
  },

  async createPurchaseOrder(payload: Record<string, unknown>): Promise<ApiPurchaseOrder> {
    const { data } = await client.post('/api/procurement/purchase-orders', payload);
    return data;
  },

  async getPurchaseOrder(id: string): Promise<ApiPurchaseOrder> {
    const { data } = await client.get(`/api/procurement/purchase-orders/${id}`);
    return data;
  },

  async updatePurchaseOrder(id: string, payload: Record<string, unknown>): Promise<ApiPurchaseOrder> {
    const { data } = await client.put(`/api/procurement/purchase-orders/${id}`, payload);
    return data;
  },

  async deletePurchaseOrder(id: string): Promise<void> {
    await client.delete(`/api/procurement/purchase-orders/${id}`);
  },

  // ── Design generation ─────────────────────────────────────────────────────
  async getDesignTemplates(): Promise<DesignTemplate[]> {
    const { data } = await client.get('/api/designs/templates');
    return data;
  },
  async generateDesign(template: string, parameters: Record<string, unknown>): Promise<GenerationResult> {
    const { data } = await client.post('/api/designs/generate', { template, parameters });
    return data;
  },

  async getProjectDesigns(projectId: string): Promise<ApiDesign[]> {
    const { data } = await client.get(`/api/projects/${projectId}/designs`);
    return data;
  },

  async createProjectDesign(projectId: string, payload: Record<string, unknown>): Promise<ApiDesign> {
    const { data } = await client.post(`/api/projects/${projectId}/designs`, payload);
    return data;
  },

  async updateProjectDesign(projectId: string, designId: string, payload: Record<string, unknown>): Promise<ApiDesign> {
    const { data } = await client.put(`/api/projects/${projectId}/designs/${designId}`, payload);
    return data;
  },

  async deleteProjectDesign(projectId: string, designId: string): Promise<void> {
    await client.delete(`/api/projects/${projectId}/designs/${designId}`);
  },

  async getDesignAlternatives(projectId: string, designId: string): Promise<ApiDesignAlternative[]> {
    const { data } = await client.get(`/api/projects/${projectId}/designs/${designId}/alternatives`);
    return data;
  },

  /** Per-project carbon and cost: estimate totals, the chosen options, and hints. */
  async getProjectCarbonCost(projectId: string): Promise<CarbonCostSummary> {
    const { data } = await client.get(`/api/projects/${projectId}/carbon-cost`);
    return data;
  },

  /** Marks one option as chosen for its design. The others are cleared. */
  async selectAlternative(projectId: string, designId: string, alternativeId: string): Promise<void> {
    await client.post(`/api/projects/${projectId}/designs/${designId}/alternatives/${alternativeId}/select`);
  },

  async createDesignAlternative(projectId: string, designId: string, payload: Record<string, unknown>): Promise<ApiDesignAlternative> {
    const { data } = await client.post(`/api/projects/${projectId}/designs/${designId}/alternatives`, payload);
    return data;
  },

  async getBoms(skip = 0, limit = 50): Promise<Paged<ApiBom>> {
    const response = await client.get('/api/procurement/boms', { params: { skip, limit } });
    return { data: response.data, total: getTotal(response) };
  },

  async createBom(payload: { project_id: string; title: string }): Promise<ApiBom> {
    const { data } = await client.post('/api/procurement/boms', payload);
    return data;
  },

  async createPoFromBom(bomId: string, payload: { supplier_name: string; supplier_id?: string; po_number?: string }): Promise<ApiPurchaseOrder> {
    const { data } = await client.post(`/api/procurement/boms/${bomId}/create-po`, payload);
    return data;
  },

  async getSensors(): Promise<ApiSensor[]> {
    const { data } = await client.get('/api/digital-twin/sensors');
    return data;
  },

  async createSensor(payload: Record<string, unknown>): Promise<ApiSensor> {
    const { data } = await client.post('/api/digital-twin/sensors', payload);
    return data;
  },

  async deleteSensor(id: string): Promise<void> {
    await client.delete(`/api/digital-twin/sensors/${id}`);
  },

  async getSensorReadings(sensorId: string, limit = 60): Promise<ApiReading[]> {
    const { data } = await client.get(`/api/digital-twin/sensors/${sensorId}/readings`, { params: { limit } });
    return data;
  },

  async addSensorReading(sensorId: string, payload: { value: number; recorded_at?: string }): Promise<ApiReading> {
    const { data } = await client.post(`/api/digital-twin/sensors/${sensorId}/readings`, payload);
    return data;
  },

  async importSensorData(formData: FormData): Promise<{ imported: number; errors: string[] }> {
    const { data } = await client.post('/api/digital-twin/import', formData, {
      headers: { 'Content-Type': 'multipart/form-data' },
    });
    return data;
  },

  async getReports(skip = 0, limit = 100): Promise<Paged<ApiReport>> {
    const response = await client.get('/api/reports', { params: { skip, limit } });
    return { data: response.data, total: getTotal(response) };
  },

  /** The report as the server's print page (HTML), fetched with the session token. */
  async getReportPrintPage(id: string): Promise<string> {
    const { data } = await client.get<string>(`/api/reports/${id}/print`, { responseType: 'text' });
    return data;
  },

  async getReport(id: string): Promise<ApiReport> {
    const { data } = await client.get(`/api/reports/${id}`);
    return data;
  },

  async createReport(payload: Record<string, unknown>): Promise<ApiReport> {
    const { data } = await client.post('/api/reports', payload);
    return data;
  },

  async deleteReport(id: string): Promise<void> {
    await client.delete(`/api/reports/${id}`);
  },

  async approveReport(id: string): Promise<ApiReport> {
    const { data } = await client.post(`/api/reports/${id}/approve`);
    return data;
  },

  async rejectReport(id: string, reason: string): Promise<ApiReport> {
    const { data } = await client.post(`/api/reports/${id}/reject`, { reason });
    return data;
  },

  async getReportTemplates(): Promise<ApiReportTemplate[]> {
    const { data } = await client.get('/api/reports/templates');
    return data;
  },

  async updateReportStatus(id: string, status: string): Promise<{ id: string; status: string }> {
    const { data } = await client.patch(`/api/reports/${id}/status`, { status });
    return data;
  },

  async checkCompliance(designType: string, params: Record<string, unknown>): Promise<ApiComplianceResult> {
    const { data } = await client.post('/api/compliance/check', { design_type: designType, params });
    return data;
  },

  async analyseAnomalies(rates: Record<string, number>): Promise<ApiAnomalyResult> {
    const { data } = await client.post('/api/anomaly/analyse', { rates });
    return data;
  },

  async askAssistant(question: string, projectId?: string): Promise<Record<string, unknown>> {
    const { data } = await client.post('/api/assistant/ask', {
      question,
      project_id: projectId,
    });
    return data;
  },

  async aiAssist(prompt: string, contextType?: string): Promise<string> {
    const { data } = await client.post('/api/ai/assist', { prompt, context_type: contextType });
    return data?.result ?? data?.response ?? data?.message ?? String(data);
  },

  async getAiStatus(): Promise<Record<string, unknown>> {
    const { data } = await client.get('/api/ai/status');
    return data;
  },

  async calculateCarbon(payload: Record<string, unknown>): Promise<Record<string, unknown>> {
    const { data } = await client.post('/api/carbon/calculate', payload);
    return data;
  },
};

export default api;
