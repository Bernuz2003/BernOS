import { useState, type Dispatch, type SetStateAction } from "react";
import { Plus, Save } from "lucide-react";

import {
  createManagedMcpServer,
  reloadMcpRuntime,
  type ManagedMcpManualServerCreateRequest,
} from "../../../../lib/api";
import { useSessionsStore } from "../../../../store/sessions-store";

interface ManualServerDraft {
  serverId: string;
  displayName: string;
  description: string;
  command: string;
  argsText: string;
  cwd: string;
  envText: string;
  timeoutMs: string;
  toolPrefix: string;
  exposedToolsText: string;
  trustPolicy: string;
  approvalPolicy: string;
  rootsPolicy: string;
  defaultGlobalState: string;
  defaultAllowlisted: boolean;
  capabilityCategoriesText: string;
}

const DEFAULT_DRAFT: ManualServerDraft = {
  serverId: "",
  displayName: "",
  description: "",
  command: "",
  argsText: "",
  cwd: "",
  envText: "",
  timeoutMs: "15000",
  toolPrefix: "",
  exposedToolsText: "",
  trustPolicy: "untrusted",
  approvalPolicy: "direct",
  rootsPolicy: "enabled",
  defaultGlobalState: "installed_disabled",
  defaultAllowlisted: false,
  capabilityCategoriesText: "",
};

export function ManualAddPanel() {
  const refreshLobby = useSessionsStore((state) => state.refresh);
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<ManualServerDraft>(DEFAULT_DRAFT);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleCreate() {
    setBusy(true);
    setError(null);
    try {
      await createManagedMcpServer(draftToRequest(draft));
      await reloadMcpRuntime();
      await refreshLobby();
      setDraft(DEFAULT_DRAFT);
      setOpen(false);
    } catch (createError) {
      setError(
        createError instanceof Error ? createError.message : "Failed to create managed MCP server",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="rounded-3xl border border-slate-200 bg-slate-50 p-5">
      <div className="flex flex-col gap-3 xl:flex-row xl:items-start xl:justify-between">
        <div>
          <div className="text-xs font-bold uppercase tracking-[0.2em] text-slate-400">
            Manual Add
          </div>
          <h3 className="mt-2 text-xl font-bold tracking-tight text-slate-900">
            Add a managed MCP server manually
          </h3>
          <p className="mt-2 max-w-3xl text-sm text-slate-500">
            Use this path when a server is not coming from the registry import flow,
            or when you need a custom stdio transport definition under the same
            managed registry and runtime reload lifecycle.
          </p>
        </div>

        <button
          type="button"
          onClick={() => setOpen((current) => !current)}
          className="inline-flex items-center gap-2 rounded-full border border-slate-200 bg-white px-4 py-2 text-sm font-semibold text-slate-700 transition hover:border-slate-300 hover:bg-slate-50"
        >
          <Plus className="h-4 w-4" />
          {open ? "Hide Form" : "Manual Add"}
        </button>
      </div>

      {error ? (
        <div className="mt-4 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      ) : null}

      {open ? (
        <div className="mt-4 rounded-3xl border border-slate-200 bg-white p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="text-sm font-semibold text-slate-900">
              Manual managed server definition
            </div>
            <button
              type="button"
              onClick={() => void handleCreate()}
              disabled={busy}
              className="inline-flex items-center gap-2 rounded-full bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
            >
              <Save className="h-4 w-4" />
              Create + Reload
            </button>
          </div>

          <div className="mt-4 grid gap-4 md:grid-cols-2">
            <LabeledInput
              label="Local server id"
              value={draft.serverId}
              onChange={(value) => updateDraft("serverId", value, setDraft)}
            />
            <LabeledInput
              label="Display name"
              value={draft.displayName}
              onChange={(value) => updateDraft("displayName", value, setDraft)}
            />
            <LabeledInput
              label="Description"
              value={draft.description}
              onChange={(value) => updateDraft("description", value, setDraft)}
            />
            <LabeledInput
              label="Command"
              value={draft.command}
              onChange={(value) => updateDraft("command", value, setDraft)}
            />
            <LabeledInput
              label="Working directory"
              value={draft.cwd}
              onChange={(value) => updateDraft("cwd", value, setDraft)}
            />
            <LabeledInput
              label="Timeout ms"
              value={draft.timeoutMs}
              onChange={(value) => updateDraft("timeoutMs", value, setDraft)}
            />
            <LabeledInput
              label="Tool prefix"
              value={draft.toolPrefix}
              onChange={(value) => updateDraft("toolPrefix", value, setDraft)}
            />
            <SelectField
              label="Global state"
              value={draft.defaultGlobalState}
              options={[
                ["installed_disabled", "installed_disabled"],
                ["globally_enabled", "globally_enabled"],
              ]}
              onChange={(value) => updateDraft("defaultGlobalState", value, setDraft)}
            />
            <SelectField
              label="Trust policy"
              value={draft.trustPolicy}
              options={[
                ["untrusted", "untrusted"],
                ["trusted", "trusted"],
              ]}
              onChange={(value) => updateDraft("trustPolicy", value, setDraft)}
            />
            <SelectField
              label="Approval policy"
              value={draft.approvalPolicy}
              options={[
                ["direct", "direct"],
                ["approval_required", "approval_required"],
              ]}
              onChange={(value) => updateDraft("approvalPolicy", value, setDraft)}
            />
            <SelectField
              label="Roots policy"
              value={draft.rootsPolicy}
              options={[
                ["enabled", "enabled"],
                ["disabled", "disabled"],
              ]}
              onChange={(value) => updateDraft("rootsPolicy", value, setDraft)}
            />
          </div>

          <div className="mt-4 grid gap-4 md:grid-cols-2">
            <TextAreaField
              label="Args"
              value={draft.argsText}
              onChange={(value) => updateDraft("argsText", value, setDraft)}
              placeholder="One arg per line"
            />
            <TextAreaField
              label="Exposed tools"
              value={draft.exposedToolsText}
              onChange={(value) => updateDraft("exposedToolsText", value, setDraft)}
              placeholder="Comma separated tool names"
            />
          </div>

          <div className="mt-4 grid gap-4 md:grid-cols-2">
            <TextAreaField
              label="Transport env"
              value={draft.envText}
              onChange={(value) => updateDraft("envText", value, setDraft)}
              placeholder="KEY=value per line"
            />
            <TextAreaField
              label="Capability categories"
              value={draft.capabilityCategoriesText}
              onChange={(value) =>
                updateDraft("capabilityCategoriesText", value, setDraft)
              }
              placeholder="Comma separated categories"
            />
          </div>

          <label className="mt-4 flex items-center gap-3 rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm font-medium text-slate-700">
            <input
              type="checkbox"
              checked={draft.defaultAllowlisted}
              onChange={(event) =>
                setDraft((current) => ({
                  ...current,
                  defaultAllowlisted: event.target.checked,
                }))
              }
              className="h-4 w-4 rounded border-slate-300 text-slate-900 focus:ring-slate-400"
            />
            Default allowlisted
          </label>
        </div>
      ) : null}
    </section>
  );
}

function draftToRequest(
  draft: ManualServerDraft,
): ManagedMcpManualServerCreateRequest {
  return {
    serverId: draft.serverId,
    displayName: draft.displayName,
    description: emptyToNull(draft.description),
    transport: {
      kind: "stdio",
      command: draft.command,
      args: splitLines(draft.argsText),
      cwd: emptyToNull(draft.cwd),
      env: parseEnvLines(draft.envText),
      timeoutMs: Number.parseInt(draft.timeoutMs, 10) || 1,
    },
    trustPolicy: draft.trustPolicy,
    approvalPolicy: draft.approvalPolicy,
    rootsPolicy: draft.rootsPolicy,
    defaultGlobalState: draft.defaultGlobalState,
    toolPrefix: emptyToNull(draft.toolPrefix),
    exposedTools: splitCsv(draft.exposedToolsText),
    defaultAllowlisted: draft.defaultAllowlisted,
    capabilityCategories: splitCsv(draft.capabilityCategoriesText),
  };
}

function updateDraft(
  field: keyof ManualServerDraft,
  value: string,
  setDraft: Dispatch<SetStateAction<ManualServerDraft>>,
) {
  setDraft((current) => ({
    ...current,
    [field]: value,
  }));
}

function splitLines(value: string): string[] {
  return value
    .split("\n")
    .map((item) => item.trim())
    .filter(Boolean);
}

function splitCsv(value: string): string[] {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function parseEnvLines(value: string): Record<string, string> {
  return splitLines(value).reduce<Record<string, string>>((acc, line) => {
    const separatorIndex = line.indexOf("=");
    if (separatorIndex === -1) {
      acc[line] = "";
      return acc;
    }
    const key = line.slice(0, separatorIndex).trim();
    const envValue = line.slice(separatorIndex + 1);
    if (key) {
      acc[key] = envValue;
    }
    return acc;
  }, {});
}

function emptyToNull(value: string): string | null {
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function LabeledInput({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="block">
      <div className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-500">
        {label}
      </div>
      <input
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="w-full rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-slate-400 focus:bg-white"
      />
    </label>
  );
}

function TextAreaField({
  label,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
}) {
  return (
    <label className="block">
      <div className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-500">
        {label}
      </div>
      <textarea
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder={placeholder}
        rows={4}
        className="w-full rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-slate-400 focus:bg-white"
      />
    </label>
  );
}

function SelectField({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: Array<[string, string]>;
  onChange: (value: string) => void;
}) {
  return (
    <label className="block">
      <div className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-500">
        {label}
      </div>
      <select
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="w-full rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-slate-400 focus:bg-white"
      >
        {options.map(([optionValue, optionLabel]) => (
          <option key={optionValue} value={optionValue}>
            {optionLabel}
          </option>
        ))}
      </select>
    </label>
  );
}
