import { invoke } from "@tauri-apps/api/core";

import type {
  FilesystemBoundaryPolicyInput,
  PathGrantInput,
  SendInputResult,
  StartSessionResult,
  TurnControlResult,
  WebBoundaryPolicyInput,
} from "./index";

export interface StartSessionInput {
  prompt: string;
  quotaTokens: number | null;
  quotaSyscalls: number | null;
  capabilityCategories?: string[];
  pathGrants?: PathGrantInput[];
  filesystemBoundary?: FilesystemBoundaryPolicyInput;
  webBoundary?: WebBoundaryPolicyInput;
}

export async function startSession(
  input: StartSessionInput,
): Promise<StartSessionResult> {
  const session = await invoke<{
    session_id: string;
    pid: number;
  }>("start_session", {
    prompt: input.prompt,
    quotaTokens: input.quotaTokens,
    quotaSyscalls: input.quotaSyscalls,
    capabilityCategories: input.capabilityCategories ?? [],
    pathGrants:
      input.pathGrants?.map((grant) => ({
        root: grant.root,
        access_mode: grant.accessMode,
        capsule: grant.capsule ?? null,
        label: grant.label ?? null,
      })) ?? null,
    filesystemBoundary: input.filesystemBoundary
      ? {
          mode: input.filesystemBoundary.mode,
          write_enabled_by_default: input.filesystemBoundary.writeEnabledByDefault,
          denied_paths: input.filesystemBoundary.deniedPaths,
          denied_subtrees: input.filesystemBoundary.deniedSubtrees,
          write_denied_paths: input.filesystemBoundary.writeDeniedPaths,
          sensitive_path_overrides: input.filesystemBoundary.sensitivePathOverrides,
        }
      : null,
    webBoundary: input.webBoundary
      ? {
          mode: input.webBoundary.mode,
          denied_hosts: input.webBoundary.deniedHosts,
          denied_url_patterns: input.webBoundary.deniedUrlPatterns,
          restricted_schemes: input.webBoundary.restrictedSchemes,
        }
      : null,
  });

  return {
    sessionId: session.session_id,
    pid: session.pid,
  };
}

export async function resumeSession(
  sessionId: string,
): Promise<StartSessionResult> {
  const session = await invoke<{
    session_id: string;
    pid: number;
  }>("resume_session", { sessionId });

  return {
    sessionId: session.session_id,
    pid: session.pid,
  };
}

export async function sendSessionInput(payload: {
  pid?: number | null;
  sessionId?: string | null;
  prompt: string;
}): Promise<SendInputResult> {
  const result = await invoke<{
    pid: number;
    state: string;
  }>("send_session_input", {
    pid: payload.pid ?? null,
    sessionId: payload.sessionId ?? null,
    prompt: payload.prompt,
  });

  return {
    pid: result.pid,
    state: result.state,
  };
}

export async function continueSessionOutput(
  pid: number,
): Promise<TurnControlResult> {
  const result = await invoke<{
    pid: number;
    state: string;
    action: string;
  }>("continue_session_output", { pid });

  return {
    pid: result.pid,
    state: result.state,
    action: result.action,
  };
}

export async function stopSessionOutput(pid: number): Promise<TurnControlResult> {
  const result = await invoke<{
    pid: number;
    state: string;
    action: string;
  }>("stop_session_output", { pid });

  return {
    pid: result.pid,
    state: result.state,
    action: result.action,
  };
}

export async function deleteSession(sessionId: string): Promise<void> {
  await invoke("delete_session", { sessionId });
}
