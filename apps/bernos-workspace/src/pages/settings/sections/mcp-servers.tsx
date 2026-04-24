import { useState, type Dispatch, type SetStateAction } from "react";
import { Link } from "react-router-dom";
import { FlaskConical, RefreshCcw, Save, SquarePen, Trash2 } from "lucide-react";

import {
  reloadMcpRuntime,
  removeManagedMcpServer,
  testManagedMcpServer,
  updateManagedMcpServer,
  type ManagedMcpServer,
  type ManagedMcpServerTestResult,
  type ManagedMcpServerUpdateRequest,
  type McpStatus,
} from "../../../lib/api";
import { useSessionsStore } from "../../../store/sessions-store";
import { CatalogImportPanel } from "./mcp-servers/catalog-panel";
import { ManualAddPanel } from "./mcp-servers/manual-add-panel";

interface SettingsMcpServersSectionProps {
  mcp: McpStatus | null;
}

interface ManagedMcpServerDraft {
  displayName: string;
  description: string;
  command: string;
  argsText: string;
  cwd: string;
  envText: string;
  timeoutMs: string;
  toolPrefix: string;
  exposedToolsText: string;
  capabilityCategoriesText: string;
  trustPolicy: string;
  approvalPolicy: string;
  rootsPolicy: string;
  defaultGlobalState: string;
  defaultAllowlisted: boolean;
}

export function SettingsMcpServersSection({
  mcp,
}: SettingsMcpServersSectionProps) {
  const refreshLobby = useSessionsStore((state) => state.refresh);
  const managedServers = mcp?.managedServers ?? [];
  const runtimeServers = mcp?.servers ?? [];
  const catalogProviders = mcp?.catalogProviders ?? [];

  const [editingServerId, setEditingServerId] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<Record<string, ManagedMcpServerDraft>>({});
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<
    Record<string, ManagedMcpServerTestResult>
  >({});

  function openEditor(server: ManagedMcpServer) {
    setEditingServerId(server.serverId);
    setDrafts((current) => ({
      ...current,
      [server.serverId]: buildDraft(server),
    }));
  }

  async function handleReload() {
    setBusyKey("reload");
    setActionError(null);
    try {
      await reloadMcpRuntime();
      await refreshLobby();
    } catch (error) {
      setActionError(
        error instanceof Error ? error.message : "Failed to reload MCP runtime",
      );
    } finally {
      setBusyKey(null);
    }
  }

  async function handleSave(server: ManagedMcpServer) {
    const draft = drafts[server.serverId];
    if (!draft) {
      return;
    }

    setBusyKey(`save:${server.serverId}`);
    setActionError(null);
    try {
      await updateManagedMcpServer(draftToRequest(server.serverId, draft));
      await reloadMcpRuntime();
      await refreshLobby();
      setEditingServerId(null);
    } catch (error) {
      setActionError(
        error instanceof Error ? error.message : "Failed to update managed MCP server",
      );
    } finally {
      setBusyKey(null);
    }
  }

  async function handleToggle(server: ManagedMcpServer, nextEnabled: boolean) {
    setBusyKey(`toggle:${server.serverId}`);
    setActionError(null);
    try {
      await updateManagedMcpServer({
        ...serverToRequest(server),
        defaultGlobalState: nextEnabled
          ? "globally_enabled"
          : "installed_disabled",
      });
      await reloadMcpRuntime();
      await refreshLobby();
    } catch (error) {
      setActionError(
        error instanceof Error ? error.message : "Failed to toggle managed MCP server",
      );
    } finally {
      setBusyKey(null);
    }
  }

  async function handleRemove(server: ManagedMcpServer) {
    if (
      !window.confirm(
        `Remove managed MCP server '${server.displayName}' (${server.serverId})?`,
      )
    ) {
      return;
    }

    setBusyKey(`remove:${server.serverId}`);
    setActionError(null);
    try {
      await removeManagedMcpServer(server.serverId);
      await reloadMcpRuntime();
      await refreshLobby();
      setEditingServerId((current) =>
        current === server.serverId ? null : current,
      );
      setTestResults((current) => {
        const next = { ...current };
        delete next[server.serverId];
        return next;
      });
    } catch (error) {
      setActionError(
        error instanceof Error ? error.message : "Failed to remove managed MCP server",
      );
    } finally {
      setBusyKey(null);
    }
  }

  async function handleTest(server: ManagedMcpServer) {
    setBusyKey(`test:${server.serverId}`);
    setActionError(null);
    try {
      const result = await testManagedMcpServer(server.serverId);
      setTestResults((current) => ({
        ...current,
        [server.serverId]: result,
      }));
      await refreshLobby();
    } catch (error) {
      setActionError(
        error instanceof Error ? error.message : "Failed to test MCP discovery",
      );
    } finally {
      setBusyKey(null);
    }
  }

  return (
    <section
      id="mcp-servers"
      className="rounded-3xl border border-slate-200 bg-white p-6 shadow-sm"
    >
      <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
        <div>
          <div className="text-xs font-bold uppercase tracking-[0.2em] text-slate-400">
            MCP Servers
          </div>
          <h2 className="mt-2 text-2xl font-bold tracking-tight text-slate-900">
            Managed global MCP registry
          </h2>
          <p className="mt-2 max-w-3xl text-sm text-slate-500">
            Administra qui il managed registry globale: edit delle transport
            config, enable or disable, discovery test isolato e reload del
            runtime bridge senza restart del kernel.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <Link
            to="/resources"
            className="rounded-full border border-slate-200 px-4 py-2 text-sm font-semibold text-slate-700 transition hover:border-slate-300 hover:bg-slate-50"
          >
            Runtime Observability
          </Link>
          <button
            type="button"
            onClick={() => void handleReload()}
            disabled={busyKey === "reload"}
            className="inline-flex items-center gap-2 rounded-full bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
          >
            <RefreshCcw className="h-4 w-4" />
            Reload Runtime
          </button>
        </div>
      </div>

      <div className="mt-6 grid gap-4 md:grid-cols-3">
        <SummaryCard label="Managed servers" value={managedServers.length} />
        <SummaryCard
          label="Runtime active"
          value={
            runtimeServers.filter((server) => server.health !== "offline").length
          }
        />
        <SummaryCard label="Catalog providers" value={catalogProviders.length} />
      </div>

      {catalogProviders.length > 0 ? (
        <div className="mt-5 flex flex-wrap gap-2">
          {catalogProviders.map((provider) => (
            <span
              key={provider.providerId}
              className="rounded-full border border-slate-200 bg-slate-50 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-slate-600"
            >
              {provider.official ? "official" : "community"} · {provider.label}
            </span>
          ))}
        </div>
      ) : null}

      {actionError ? (
        <div className="mt-5 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {actionError}
        </div>
      ) : null}

      <div className="mt-6 grid gap-4">
        <CatalogImportPanel initialProviders={catalogProviders} />
        <ManualAddPanel />
      </div>

      {managedServers.length === 0 ? (
        <div className="mt-6 rounded-2xl border border-dashed border-slate-200 bg-slate-50 px-5 py-6 text-sm text-slate-500">
          Nessun managed MCP server presente nel registry. Usa i pannelli sopra
          per importare server dal catalogo MCP o aggiungerne uno manualmente,
          poi questa stessa superficie resterà il punto di amministrazione per
          edit, remove, enable/disable, test e reload.
        </div>
      ) : (
        <div className="mt-6 space-y-4">
          {managedServers.map((server) => {
            const runtime = runtimeServers.find(
              (candidate) => candidate.serverId === server.serverId,
            );
            const testResult =
              testResults[server.serverId] ?? server.lastTestResult;
            const draft = drafts[server.serverId];
            const isEditing = editingServerId === server.serverId;
            const previewTools = testResult?.discoveredTools ?? [];
            const previewPrompts = testResult?.prompts ?? [];
            const previewResources = testResult?.resources ?? [];

            return (
              <article
                key={server.serverId}
                className="rounded-3xl border border-slate-200 bg-slate-50 p-5"
              >
                <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
                  <div>
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-lg font-semibold text-slate-900">
                        {server.displayName}
                      </h3>
                      <span className="rounded-full border border-slate-200 bg-white px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-slate-600">
                        {server.serverId}
                      </span>
                      <span className="rounded-full border border-slate-200 bg-white px-2.5 py-1 text-[10px] font-bold uppercase tracking-wider text-slate-600">
                        {server.sourceKind}
                      </span>
                    </div>
                    <div className="mt-2 text-sm text-slate-500">
                      {server.description || "No managed description available."}
                    </div>
                  </div>

                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={() => void handleTest(server)}
                      disabled={busyKey === `test:${server.serverId}`}
                      className="inline-flex items-center gap-2 rounded-full border border-slate-200 bg-white px-3 py-2 text-sm font-semibold text-slate-700 transition hover:border-slate-300 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      <FlaskConical className="h-4 w-4" />
                      Test Discovery
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void handleToggle(
                          server,
                          server.defaultGlobalState !== "globally_enabled",
                        )
                      }
                      disabled={busyKey === `toggle:${server.serverId}`}
                      className="rounded-full border border-slate-200 bg-white px-3 py-2 text-sm font-semibold text-slate-700 transition hover:border-slate-300 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      {server.defaultGlobalState === "globally_enabled"
                        ? "Disable"
                        : "Enable"}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        isEditing ? setEditingServerId(null) : openEditor(server)
                      }
                      disabled={busyKey !== null && busyKey !== `save:${server.serverId}`}
                      className="inline-flex items-center gap-2 rounded-full border border-slate-200 bg-white px-3 py-2 text-sm font-semibold text-slate-700 transition hover:border-slate-300 hover:bg-slate-100 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      <SquarePen className="h-4 w-4" />
                      {isEditing ? "Close" : "Edit"}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleRemove(server)}
                      disabled={busyKey === `remove:${server.serverId}`}
                      className="inline-flex items-center gap-2 rounded-full border border-rose-200 bg-rose-50 px-3 py-2 text-sm font-semibold text-rose-700 transition hover:border-rose-300 hover:bg-rose-100 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                      <Trash2 className="h-4 w-4" />
                      Remove
                    </button>
                  </div>
                </div>

                <div className="mt-5 grid gap-4 lg:grid-cols-4">
                  <MetricCard
                    label="Global state"
                    value={server.defaultGlobalState}
                  />
                  <MetricCard
                    label="Runtime health"
                    value={runtime?.health ?? "not_loaded"}
                  />
                  <MetricCard
                    label="Reachability"
                    value={formatReachability(runtime, testResult)}
                  />
                  <MetricCard
                    label="Transport"
                    value={`${server.transportKind} · ${server.trustPolicy}`}
                  />
                </div>

                <div className="mt-4 flex flex-wrap gap-2">
                  <Chip label={`approval: ${server.approvalPolicy}`} />
                  <Chip label={`roots: ${server.rootsPolicy}`} />
                  <Chip
                    label={`tool prefix: ${server.toolPrefix ?? server.serverId}`}
                  />
                  <Chip
                    label={`allowlisted: ${server.defaultAllowlisted ? "yes" : "no"}`}
                  />
                  {runtime ? (
                    <Chip
                      label={`runtime tools: ${runtime.discoveredTools.length}`}
                    />
                  ) : null}
                  {testResult ? (
                    <Chip label={`last test: ${formatTimestamp(testResult.testedAtMs)}`} />
                  ) : null}
                </div>

                <div className="mt-5 grid gap-4 lg:grid-cols-[1.1fr_0.9fr]">
                  <div className="rounded-2xl border border-slate-200 bg-white p-4">
                    <div className="text-sm font-semibold text-slate-900">
                      Transport and capability metadata
                    </div>
                    <dl className="mt-3 grid gap-3 text-sm text-slate-600 md:grid-cols-2">
                      <InfoRow label="Command" value={server.transport.command} />
                      <InfoRow
                        label="Args"
                        value={server.transport.args.join(" ") || "n/a"}
                      />
                      <InfoRow label="Cwd" value={server.transport.cwd || "n/a"} />
                      <InfoRow
                        label="Timeout"
                        value={`${server.transport.timeoutMs} ms`}
                      />
                    </dl>

                    <RequirementList
                      title="Transport env"
                      items={Object.entries(server.transport.env).map(([key, value]) => ({
                        label: `${key}=${value}`,
                      }))}
                      emptyLabel="No transport env override"
                    />
                    <RequirementList
                      title="Env requirements"
                      items={server.envRequirements.map((field) => ({
                        label: `${field.key}${field.required ? " (required)" : ""}`,
                        detail: field.description,
                      }))}
                      emptyLabel="No env requirements declared"
                    />
                    <RequirementList
                      title="Auth requirements"
                      items={server.authRequirements.map((field) => ({
                        label: `${field.key}${field.required ? " (required)" : ""}`,
                        detail: field.description,
                      }))}
                      emptyLabel="No auth requirements declared"
                    />
                  </div>

                  <div className="rounded-2xl border border-slate-200 bg-white p-4">
                    <div className="text-sm font-semibold text-slate-900">
                      Discovery preview
                    </div>
                    {testResult ? (
                      <div className="mt-3 space-y-3 text-sm">
                        <div className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-3 text-slate-700">
                          {testResult.reachable
                            ? `Reachable. Tools ${testResult.toolCount}, prompts ${testResult.promptCount}, resources ${testResult.resourceCount}.`
                            : testResult.detail || "Discovery failed."}
                        </div>
                        <RequirementList
                          title="Tools"
                          items={previewTools.map((tool) => ({
                            label: `${tool.bernosToolName} -> ${tool.targetName}`,
                            detail: tool.description,
                          }))}
                          emptyLabel="No tool preview captured"
                        />
                        <RequirementList
                          title="Prompts"
                          items={previewPrompts.map((prompt) => ({
                            label: prompt.title || prompt.name,
                            detail: prompt.description,
                          }))}
                          emptyLabel="No prompt preview captured"
                        />
                        <RequirementList
                          title="Resources"
                          items={previewResources.map((resource) => ({
                            label: resource.title || resource.name,
                            detail: resource.uri,
                          }))}
                          emptyLabel="No resource preview captured"
                        />
                      </div>
                    ) : (
                      <div className="mt-3 rounded-xl border border-dashed border-slate-200 bg-slate-50 px-4 py-4 text-sm text-slate-500">
                        Run a discovery test to preview tools, prompts and resources
                        for disabled or freshly edited servers.
                      </div>
                    )}
                  </div>
                </div>

                {server.capabilityBindings.length > 0 ? (
                  <div className="mt-4 flex flex-wrap gap-2">
                    {server.capabilityBindings.map((binding) => (
                      <span
                        key={`${server.serverId}:${binding.category}`}
                        className="rounded-full border border-slate-200 bg-white px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-slate-600"
                      >
                        {binding.previewLabel || binding.category}
                      </span>
                    ))}
                  </div>
                ) : null}

                {isEditing && draft ? (
                  <div className="mt-5 rounded-2xl border border-slate-200 bg-white p-4">
                    <div className="flex items-center justify-between gap-4">
                      <div className="text-sm font-semibold text-slate-900">
                        Edit managed server
                      </div>
                      <button
                        type="button"
                        onClick={() => void handleSave(server)}
                        disabled={busyKey === `save:${server.serverId}`}
                        className="inline-flex items-center gap-2 rounded-full bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
                      >
                        <Save className="h-4 w-4" />
                        Save + Reload
                      </button>
                    </div>

                    <div className="mt-4 grid gap-4 md:grid-cols-2">
                      <LabeledInput
                        label="Display name"
                        value={draft.displayName}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "displayName",
                            value,
                            setDrafts,
                          )
                        }
                      />
                      <LabeledInput
                        label="Description"
                        value={draft.description}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "description",
                            value,
                            setDrafts,
                          )
                        }
                      />
                      <LabeledInput
                        label="Command"
                        value={draft.command}
                        onChange={(value) =>
                          updateDraft(server.serverId, "command", value, setDrafts)
                        }
                      />
                      <LabeledInput
                        label="Working directory"
                        value={draft.cwd}
                        onChange={(value) =>
                          updateDraft(server.serverId, "cwd", value, setDrafts)
                        }
                      />
                      <LabeledInput
                        label="Timeout ms"
                        value={draft.timeoutMs}
                        onChange={(value) =>
                          updateDraft(server.serverId, "timeoutMs", value, setDrafts)
                        }
                      />
                      <LabeledInput
                        label="Tool prefix"
                        value={draft.toolPrefix}
                        onChange={(value) =>
                          updateDraft(server.serverId, "toolPrefix", value, setDrafts)
                        }
                      />
                      <SelectField
                        label="Global state"
                        value={draft.defaultGlobalState}
                        options={[
                          ["globally_enabled", "globally_enabled"],
                          ["installed_disabled", "installed_disabled"],
                        ]}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "defaultGlobalState",
                            value,
                            setDrafts,
                          )
                        }
                      />
                      <SelectField
                        label="Trust policy"
                        value={draft.trustPolicy}
                        options={[
                          ["trusted", "trusted"],
                          ["untrusted", "untrusted"],
                        ]}
                        onChange={(value) =>
                          updateDraft(server.serverId, "trustPolicy", value, setDrafts)
                        }
                      />
                      <SelectField
                        label="Approval policy"
                        value={draft.approvalPolicy}
                        options={[
                          ["direct", "direct"],
                          ["approval_required", "approval_required"],
                        ]}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "approvalPolicy",
                            value,
                            setDrafts,
                          )
                        }
                      />
                      <SelectField
                        label="Roots policy"
                        value={draft.rootsPolicy}
                        options={[
                          ["enabled", "enabled"],
                          ["disabled", "disabled"],
                        ]}
                        onChange={(value) =>
                          updateDraft(server.serverId, "rootsPolicy", value, setDrafts)
                        }
                      />
                    </div>

                    <div className="mt-4 grid gap-4 md:grid-cols-2">
                      <TextAreaField
                        label="Args"
                        value={draft.argsText}
                        onChange={(value) =>
                          updateDraft(server.serverId, "argsText", value, setDrafts)
                        }
                        placeholder="One arg per line"
                      />
                      <TextAreaField
                        label="Exposed tools"
                        value={draft.exposedToolsText}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "exposedToolsText",
                            value,
                            setDrafts,
                          )
                        }
                        placeholder="Comma separated tool names"
                      />
                      <TextAreaField
                        label="Capability categories"
                        value={draft.capabilityCategoriesText}
                        onChange={(value) =>
                          updateDraft(
                            server.serverId,
                            "capabilityCategoriesText",
                            value,
                            setDrafts,
                          )
                        }
                        placeholder="Comma separated categories, leave blank to use automatic inference"
                      />
                    </div>

                    <div className="mt-4 grid gap-4 md:grid-cols-[1fr_auto]">
                      <TextAreaField
                        label="Transport env"
                        value={draft.envText}
                        onChange={(value) =>
                          updateDraft(server.serverId, "envText", value, setDrafts)
                        }
                        placeholder="KEY=value per line"
                      />
                      <label className="flex items-center gap-3 rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm font-medium text-slate-700">
                        <input
                          type="checkbox"
                          checked={draft.defaultAllowlisted}
                          onChange={(event) =>
                            setDrafts((current) => ({
                              ...current,
                              [server.serverId]: {
                                ...current[server.serverId],
                                defaultAllowlisted: event.target.checked,
                              },
                            }))
                          }
                          className="h-4 w-4 rounded border-slate-300 text-slate-900 focus:ring-slate-400"
                        />
                        Default allowlisted
                      </label>
                    </div>
                  </div>
                ) : null}
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}

function buildDraft(server: ManagedMcpServer): ManagedMcpServerDraft {
  return {
    displayName: server.displayName,
    description: server.description || "",
    command: server.transport.command,
    argsText: server.transport.args.join("\n"),
    cwd: server.transport.cwd || "",
    envText: Object.entries(server.transport.env)
      .map(([key, value]) => `${key}=${value}`)
      .join("\n"),
    timeoutMs: String(server.transport.timeoutMs),
    toolPrefix: server.toolPrefix || "",
    exposedToolsText: server.exposedTools.join(", "),
    capabilityCategoriesText: server.capabilityBindings
      .map((binding) => binding.category)
      .join(", "),
    trustPolicy: server.trustPolicy,
    approvalPolicy: server.approvalPolicy,
    rootsPolicy: server.rootsPolicy,
    defaultGlobalState: server.defaultGlobalState,
    defaultAllowlisted: server.defaultAllowlisted,
  };
}

function serverToRequest(server: ManagedMcpServer): ManagedMcpServerUpdateRequest {
  return {
    serverId: server.serverId,
    displayName: server.displayName,
    description: server.description,
    transport: server.transport,
    trustPolicy: server.trustPolicy,
    approvalPolicy: server.approvalPolicy,
    rootsPolicy: server.rootsPolicy,
    defaultGlobalState: server.defaultGlobalState,
    toolPrefix: server.toolPrefix,
    exposedTools: server.exposedTools,
    defaultAllowlisted: server.defaultAllowlisted,
    capabilityCategories: server.capabilityBindings.map(
      (binding) => binding.category,
    ),
  };
}

function draftToRequest(
  serverId: string,
  draft: ManagedMcpServerDraft,
): ManagedMcpServerUpdateRequest {
  return {
    serverId,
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
  serverId: string,
  field: keyof ManagedMcpServerDraft,
  value: string,
  setDrafts: Dispatch<SetStateAction<Record<string, ManagedMcpServerDraft>>>,
) {
  setDrafts((current) => ({
    ...current,
    [serverId]: {
      ...current[serverId],
      [field]: value,
    },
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

function formatReachability(
  runtime: McpStatus["servers"][number] | undefined,
  testResult: ManagedMcpServerTestResult | ManagedMcpServer["lastTestResult"] | undefined,
): string {
  if (runtime) {
    return runtime.connected ? "reachable" : runtime.health;
  }
  if (!testResult) {
    return "unknown";
  }
  return testResult.reachable ? "reachable" : "unreachable";
}

function formatTimestamp(timestampMs: number): string {
  return new Date(timestampMs).toLocaleString();
}

function SummaryCard({
  label,
  value,
}: {
  label: string;
  value: number;
}) {
  return (
    <div className="rounded-2xl border border-slate-200 bg-slate-50 p-4">
      <div className="text-xs text-slate-500">{label}</div>
      <div className="mt-1 text-2xl font-bold text-slate-900">{value}</div>
    </div>
  );
}

function MetricCard({
  label,
  value,
}: {
  label: string;
  value: string;
}) {
  return (
    <div className="rounded-2xl border border-slate-200 bg-white px-4 py-3">
      <div className="text-xs text-slate-500">{label}</div>
      <div className="mt-1 text-sm font-semibold text-slate-900">{value}</div>
    </div>
  );
}

function Chip({ label }: { label: string }) {
  return (
    <span className="rounded-full border border-slate-200 bg-white px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-slate-600">
      {label}
    </span>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-3">
      <div className="text-xs font-bold uppercase tracking-wider text-slate-500">
        {label}
      </div>
      <div className="mt-1 text-slate-900">{value}</div>
    </div>
  );
}

function RequirementList({
  title,
  items,
  emptyLabel,
}: {
  title: string;
  items: Array<{ label: string; detail?: string | null }>;
  emptyLabel: string;
}) {
  return (
    <div className="mt-4">
      <div className="text-xs font-bold uppercase tracking-wider text-slate-500">
        {title}
      </div>
      {items.length === 0 ? (
        <div className="mt-2 text-sm text-slate-500">{emptyLabel}</div>
      ) : (
        <div className="mt-2 space-y-2">
          {items.map((item) => (
            <div
              key={`${title}:${item.label}`}
              className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-3 text-sm"
            >
              <div className="font-medium text-slate-900">{item.label}</div>
              {item.detail ? (
                <div className="mt-1 text-slate-500">{item.detail}</div>
              ) : null}
            </div>
          ))}
        </div>
      )}
    </div>
  );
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
