export type FontFormat = "TTF" | "OTF" | "TTC";

export interface FontFace {
  family: string;
  familyAliases: string[];
  style: string;
}

export interface FontEntry {
  canonicalPath: string;
  fileName: string;
  format: FontFormat;
  faces: FontFace[];
  loadedAt: string;
}

export interface LocalizedMessage {
  message: string;
  messageZhCn?: string;
}

export interface OperationError extends LocalizedMessage {
  path: string;
  code: string;
}

export interface AppSnapshot {
  fonts: FontEntry[];
  restoreCandidates: string[];
  exitErrors: OperationError[];
  sessionWarning?: LocalizedMessage;
}

export interface BatchResult {
  snapshot: AppSnapshot;
  changed: string[];
  skipped: string[];
  errors: OperationError[];
}

export interface BatchCompletion {
  id: number;
  operation: "load" | "unload";
  result: BatchResult;
}

export interface BatchProgress {
  id: number;
  operation: "load" | "unload";
  completed: number;
  total: number;
}

export interface InitialState {
  snapshot: AppSnapshot;
  progress: BatchProgress | null;
  completion: BatchCompletion | null;
}

export interface ExitResult {
  exiting: boolean;
  errors: OperationError[];
}
