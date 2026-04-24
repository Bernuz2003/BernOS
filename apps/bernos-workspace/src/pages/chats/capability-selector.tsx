import { formatCapabilityCategoryLabel } from "../../lib/mcp/capabilities";
import type {
  ManagedMcpCapabilityBinding,
  ManagedMcpServer,
  McpServerStatus,
  McpStatus,
} from "../../lib/api";

interface CapabilitySelectorProps {
  mcp: McpStatus | null;
  value: string[];
  disabled: boolean;
  onChange: (next: string[]) => void;
}

interface CategoryOption {
  category: string;
  label: string;
  available: boolean;
  enabledServers: ManagedMcpServer[];
  installedServers: ManagedMcpServer[];
  toolPreview: string[];
}

export function CapabilitySelector({
  mcp,
  value,
  disabled,
  onChange,
}: CapabilitySelectorProps) {
  const categories = deriveCategoryOptions(mcp);
  const availableCount = categories.filter((category) => category.available).length;

  function toggleCategory(category: string) {
    if (disabled) {
      return;
    }

    if (value.includes(category)) {
      onChange(value.filter((current) => current !== category));
      return;
    }

    onChange([...value, category]);
  }

  return (
    <div className="rounded-2xl border border-slate-200 bg-slate-50/70 p-4">
      <div className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
        <div>
          <div className="text-sm font-semibold text-slate-900">
            Session Capability Selection
          </div>
          <div className="mt-1 text-xs leading-relaxed text-slate-500">
            Scegli le capability MCP attive in questa chat. Il kernel compila la
            selezione in `allowed_tools` solo per questa sessione; i server
            globali restano amministrati da `Settings &gt; MCP Servers`. Se non
            attivi alcuna capability, questa chat non espone tool MCP anche se i
            server risultano installati, raggiungibili o globalmente abilitati.
          </div>
        </div>
        <div className="flex flex-wrap gap-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-slate-500">
          <span className="rounded-full border border-slate-200 bg-white px-3 py-1">
            installed {mcp?.managedServers.length ?? 0}
          </span>
          <span className="rounded-full border border-slate-200 bg-white px-3 py-1">
            available {availableCount}
          </span>
          <span className="rounded-full border border-sky-200 bg-sky-50 px-3 py-1 text-sky-700">
            active {value.length}
          </span>
        </div>
      </div>

      {categories.length === 0 ? (
        <div className="mt-4 rounded-2xl border border-dashed border-slate-200 bg-white/80 px-4 py-4 text-sm text-slate-500">
          Nessuna capability MCP disponibile. Importa o abilita server dal
          registry globale prima di attivarli nelle chat.
        </div>
      ) : (
        <div className="mt-4 grid gap-3 md:grid-cols-2">
          {categories.map((category) => {
            const selected = value.includes(category.category);
            const buttonDisabled = disabled || !category.available;

            return (
              <button
                key={category.category}
                type="button"
                disabled={buttonDisabled}
                onClick={() => toggleCategory(category.category)}
                className={`rounded-2xl border p-4 text-left transition ${
                  selected
                    ? "border-sky-300 bg-sky-50 shadow-sm"
                    : category.available
                      ? "border-slate-200 bg-white hover:border-slate-300 hover:bg-slate-50"
                      : "border-slate-200 bg-white/70 opacity-75"
                } disabled:cursor-not-allowed`}
              >
                <div className="flex flex-wrap items-center gap-2">
                  <div className="text-sm font-semibold text-slate-900">
                    {category.label}
                  </div>
                  <span
                    className={`rounded-full px-2.5 py-1 text-[10px] font-bold uppercase tracking-[0.16em] ${
                      selected
                        ? "border border-sky-300 bg-white text-sky-700"
                        : category.available
                          ? "border border-emerald-200 bg-emerald-50 text-emerald-700"
                          : "border border-slate-200 bg-slate-100 text-slate-500"
                    }`}
                  >
                    {selected
                      ? "active"
                      : category.available
                        ? "available"
                        : "installed only"}
                  </span>
                </div>

                <div className="mt-3 text-xs leading-relaxed text-slate-500">
                  Backing servers:{" "}
                  {(category.available
                    ? category.enabledServers
                    : category.installedServers
                  )
                    .map((server) => server.displayName)
                    .join(", ") || "n/a"}
                </div>

                <div className="mt-2 text-xs leading-relaxed text-slate-500">
                  Tool preview:{" "}
                  {category.toolPreview.length > 0
                    ? category.toolPreview.join(", ")
                    : category.available
                      ? "runtime discovery pending"
                      : "enable a backing server to expose tools in chat"}
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function deriveCategoryOptions(mcp: McpStatus | null): CategoryOption[] {
  if (!mcp) {
    return [];
  }

  const options = new Map<string, CategoryOption>();

  for (const server of mcp.managedServers) {
    for (const binding of server.capabilityBindings) {
      const current = options.get(binding.category);
      const next = current ?? {
        category: binding.category,
        label:
          binding.previewLabel || formatCapabilityCategoryLabel(binding.category),
        available: false,
        enabledServers: [],
        installedServers: [],
        toolPreview: [],
      };
      next.installedServers.push(server);
      if (server.defaultGlobalState === "globally_enabled") {
        next.available = true;
        next.enabledServers.push(server);
      }
      options.set(binding.category, next);
    }
  }

  for (const category of mcp.availableCapabilityCategories) {
    const current = options.get(category.category);
    if (current) {
      current.available = true;
      if (!current.label.trim()) {
        current.label =
          category.previewLabel || formatCapabilityCategoryLabel(category.category);
      }
      continue;
    }
    options.set(category.category, {
      category: category.category,
      label:
        category.previewLabel || formatCapabilityCategoryLabel(category.category),
      available: true,
      enabledServers: [],
      installedServers: [],
      toolPreview: [],
    });
  }

  for (const option of options.values()) {
    option.toolPreview = deriveToolPreview(option.category, option.enabledServers, mcp.servers);
  }

  return Array.from(options.values()).sort((left, right) =>
    left.label.localeCompare(right.label),
  );
}

function deriveToolPreview(
  category: string,
  servers: ManagedMcpServer[],
  runtimeServers: McpServerStatus[],
): string[] {
  const preview = new Set<string>();

  for (const server of servers) {
    const runtime = runtimeServers.find(
      (candidate) => candidate.serverId === server.serverId,
    );
    if (!runtime) {
      continue;
    }

    const matchingBindings = server.capabilityBindings.filter(
      (binding) => binding.category === category,
    );
    for (const tool of runtime.discoveredTools) {
      if (
        matchingBindings.some((binding) =>
          bindingAllowsTool(binding, tool.targetName, tool.bernosToolName),
        )
      ) {
        preview.add(tool.bernosToolName);
      }
    }
  }

  return Array.from(preview).sort().slice(0, 5);
}

function bindingAllowsTool(
  binding: ManagedMcpCapabilityBinding,
  targetName: string,
  bernosToolName: string,
): boolean {
  if (binding.toolSubset.length === 0) {
    return true;
  }

  return binding.toolSubset.some(
    (candidate) => candidate === targetName || candidate === bernosToolName,
  );
}
