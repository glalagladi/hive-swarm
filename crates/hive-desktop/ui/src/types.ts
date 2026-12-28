export type WorkerStatus =
  | "spawning"
  | "running"
  | "waiting"
  | "idle"
  | "closing"
  | "closed"
  | "failed";

export type AgentRole = "coordinator" | "worker" | "verifier";
export type ApprovalMode = "auto" | "ask";
export type Provider = "mistral" | "ollama" | "llama_cpp";
export type Theme = "highland" | "tokyo_night" | "catppuccin";
export type TokenSource = "vault" | "session" | "environment" | "none";

export interface Settings {
  provider: Provider;
  model: string;
  base_url: string;
  plan_timeout: number;
  verification_timeout: number;
  command_timeout: number;
  approval_mode: ApprovalMode;
  theme: Theme;
  dark_mode: boolean;
  repository: string;
}

export interface SettingsView extends Settings {
  has_token: boolean;
  token_source: TokenSource;
  vault_available: boolean;
  vault_error: string | null;
}

export interface CommandSpec {
  program: string;
  args: string[];
}

export interface WorkerPlan {
  name: string;
  role: string;
  objective: string;
  ownership: string[];
  done_criteria: string;
  allowed_commands: CommandSpec[];
}

export interface Plan {
  task: string;
  workers: WorkerPlan[];
  verification_commands: CommandSpec[];
}

export interface Run {
  id: string;
  task: string;
  repository: string;
  status: string;
  plan_json: string | null;
  integration_workspace: string | null;
  created_at: string;
  base_commit: string | null;
}

export interface Worker {
  id: string;
  run_id: string;
  name: string;
  role: AgentRole;
  status: WorkerStatus;
  session_id: string | null;
  workspace: string;
  branch: string | null;
  spec_json: string;
  created_at: string;
  updated_at: string;
}

export interface BoardPost {
  id: string;
  run_id: string;
  author_id: string;
  author: string;
  content: string;
  mentions: string[];
  created_at: string;
}

export interface VerificationResult {
  command: CommandSpec;
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
}

export interface VerificationRecord {
  id: string;
  run_id: string;
  results: VerificationResult[];
  passed: boolean;
  created_at: string;
}

export interface RunDetail {
  run: Run;
  workers: Worker[];
  board: BoardPost[];
  verifications: VerificationRecord[];
}

export interface EventRecord {
  id: number;
  run_id: string;
  worker_id: string;
  kind: string;
  payload: any;
  created_at: string;
}

export interface HiveEvent {
  run_id: string;
  worker_id: string;
  kind: string;
  payload: any;
}

export interface DiffReview {
  base_commit: string;
  stat: string;
  diff: string;
  status: string;
}

export interface PlanView {
  run_id: string;
  plan: Plan;
}

export interface Approval {
  id: string;
  turn_id: string;
  title: string;
  request: unknown;
}
