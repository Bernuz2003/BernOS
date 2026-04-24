import { useEffect, useState } from "react";
import { Download, Search } from "lucide-react";

import {
  importMcpCatalogServer,
  listMcpCatalogProviders,
  reloadMcpRuntime,
  searchMcpCatalog,
  type ManagedMcpCatalogImportRequest,
  type McpCatalogPackage,
  type McpCatalogProvider,
} from "../../../../lib/api";
import { useSessionsStore } from "../../../../store/sessions-store";

interface CatalogImportPanelProps {
  initialProviders: McpCatalogProvider[];
}

interface CatalogImportDraft {
  serverId: string;
  displayName: string;
  description: string;
  toolPrefix: string;
  exposedToolsText: string;
  defaultAllowlisted: boolean;
  defaultGlobalState: string;
  trustPolicy: string;
  approvalPolicy: string;
  rootsPolicy: string;
  capabilityCategoriesText: string;
  transportEnvText: string;
}

export function CatalogImportPanel({
  initialProviders,
}: CatalogImportPanelProps) {
  const refreshLobby = useSessionsStore((state) => state.refresh);
  const [providers, setProviders] = useState<McpCatalogProvider[]>(initialProviders);
  const [selectedProviderId, setSelectedProviderId] = useState<string>(
    initialProviders.find((provider) => provider.official)?.providerId ??
      initialProviders[0]?.providerId ??
      "",
  );
  const [searchText, setSearchText] = useState("");
  const [searchResults, setSearchResults] = useState<McpCatalogPackage[]>([]);
  const [selectedPackage, setSelectedPackage] = useState<McpCatalogPackage | null>(null);
  const [importDraft, setImportDraft] = useState<CatalogImportDraft | null>(null);
  const [busy, setBusy] = useState<"providers" | "search" | "import" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    async function loadProviders() {
      try {
        const loaded = await listMcpCatalogProviders();
        if (cancelled || loaded.length === 0) {
          return;
        }
        setProviders(loaded);
        setSelectedProviderId((current) =>
          current || loaded.find((provider) => provider.official)?.providerId || loaded[0].providerId,
        );
      } catch (loadError) {
        if (!cancelled) {
          setProviders(initialProviders);
        }
      }
    }

    void loadProviders();

    return () => {
      cancelled = true;
    };
  }, [initialProviders]);

  async function handleSearch() {
    if (!selectedProviderId) {
      setError("Select a catalog provider before searching.");
      return;
    }

    setBusy("search");
    setError(null);
    try {
      const result = await searchMcpCatalog({
        providerId: selectedProviderId,
        search: emptyToNull(searchText),
        cursor: null,
        limit: 12,
        version: "latest",
      });
      setSearchResults(result.packages);
      if (selectedPackage && !result.packages.some((pkg) => pkg.packageId === selectedPackage.packageId)) {
        setSelectedPackage(null);
        setImportDraft(null);
      }
    } catch (searchError) {
      setError(
        searchError instanceof Error ? searchError.message : "Failed to search MCP catalog",
      );
    } finally {
      setBusy(null);
    }
  }

  async function handleImport() {
    if (!selectedPackage || !importDraft) {
      return;
    }

    setBusy("import");
    setError(null);
    try {
      await importMcpCatalogServer(draftToRequest(selectedPackage, importDraft));
      await reloadMcpRuntime();
      await refreshLobby();
      setSelectedPackage(null);
      setImportDraft(null);
    } catch (importError) {
      setError(
        importError instanceof Error ? importError.message : "Failed to import MCP server",
      );
    } finally {
      setBusy(null);
    }
  }

  return (
    <section className="rounded-3xl border border-slate-200 bg-slate-50 p-5">
      <div className="flex flex-col gap-3 xl:flex-row xl:items-start xl:justify-between">
        <div>
          <div className="text-xs font-bold uppercase tracking-[0.2em] text-slate-400">
            Catalog Import
          </div>
          <h3 className="mt-2 text-xl font-bold tracking-tight text-slate-900">
            Import from MCP registry / marketplace
          </h3>
          <p className="mt-2 max-w-3xl text-sm text-slate-500">
            Search a provider-backed catalog, review the normalized package preview
            and persist it into the managed registry with safe disabled-by-default
            semantics unless you explicitly enable it.
          </p>
        </div>
      </div>

      <div className="mt-4 grid gap-4 md:grid-cols-[220px_1fr_auto]">
        <label className="block">
          <div className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-500">
            Provider
          </div>
          <select
            value={selectedProviderId}
            onChange={(event) => setSelectedProviderId(event.target.value)}
            className="w-full rounded-2xl border border-slate-200 bg-white px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-slate-400"
          >
            {providers.map((provider) => (
              <option key={provider.providerId} value={provider.providerId}>
                {provider.official ? "Official" : "Community"} · {provider.label}
              </option>
            ))}
          </select>
        </label>

        <label className="block">
          <div className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-500">
            Search
          </div>
          <input
            value={searchText}
            onChange={(event) => setSearchText(event.target.value)}
            placeholder="github, filesystem, postgres..."
            className="w-full rounded-2xl border border-slate-200 bg-white px-4 py-3 text-sm text-slate-900 outline-none transition focus:border-slate-400"
          />
        </label>

        <button
          type="button"
          onClick={() => void handleSearch()}
          disabled={busy === "search" || !selectedProviderId}
          className="mt-6 inline-flex items-center justify-center gap-2 rounded-full bg-slate-900 px-4 py-3 text-sm font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
        >
          <Search className="h-4 w-4" />
          Search
        </button>
      </div>

      {error ? (
        <div className="mt-4 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      ) : null}

      {searchResults.length === 0 ? (
        <div className="mt-4 rounded-2xl border border-dashed border-slate-200 bg-white px-4 py-4 text-sm text-slate-500">
          Run a catalog search to import servers directly from the MCP ecosystem.
        </div>
      ) : (
        <div className="mt-4 grid gap-4 xl:grid-cols-[1.2fr_1fr]">
          <div className="space-y-3">
            {searchResults.map((pkg) => (
              <button
                key={`${pkg.providerId}:${pkg.packageId}`}
                type="button"
                onClick={() => {
                  setSelectedPackage(pkg);
                  setImportDraft(buildImportDraft(pkg));
                }}
                className={`w-full rounded-3xl border px-4 py-4 text-left transition ${
                  selectedPackage?.packageId === pkg.packageId
                    ? "border-slate-900 bg-white shadow-sm"
                    : "border-slate-200 bg-white hover:border-slate-300"
                }`}
              >
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold text-slate-900">
                    {pkg.displayName}
                  </span>
                  <span className="rounded-full border border-slate-200 bg-slate-50 px-2 py-1 text-[11px] font-bold uppercase tracking-wider text-slate-600">
                    {pkg.transportKind}
                  </span>
                </div>
                <div className="mt-1 text-xs text-slate-500">{pkg.packageId}</div>
                {pkg.description ? (
                  <div className="mt-2 text-sm text-slate-600">{pkg.description}</div>
                ) : null}
                <div className="mt-3 flex flex-wrap gap-2">
                  {pkg.recommendedCapabilityCategories.map((category) => (
                    <span
                      key={`${pkg.packageId}:${category}`}
                      className="rounded-full border border-slate-200 bg-slate-50 px-3 py-1 text-[11px] font-bold uppercase tracking-wider text-slate-600"
                    >
                      {category}
                    </span>
                  ))}
                </div>
              </button>
            ))}
          </div>

          <div className="rounded-3xl border border-slate-200 bg-white p-4">
            {selectedPackage && importDraft ? (
              <>
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <div className="text-sm font-semibold text-slate-900">
                      {selectedPackage.displayName}
                    </div>
                    <div className="mt-1 text-xs text-slate-500">
                      {selectedPackage.packageId}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleImport()}
                    disabled={busy === "import"}
                    className="inline-flex items-center gap-2 rounded-full bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-60"
                  >
                    <Download className="h-4 w-4" />
                    Import + Reload
                  </button>
                </div>

                <div className="mt-4 grid gap-4 md:grid-cols-2">
                  <LabeledInput
                    label="Local server id"
                    value={importDraft.serverId}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, serverId: value } : current,
                      )
                    }
                  />
                  <LabeledInput
                    label="Display name"
                    value={importDraft.displayName}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, displayName: value } : current,
                      )
                    }
                  />
                  <LabeledInput
                    label="Description"
                    value={importDraft.description}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, description: value } : current,
                      )
                    }
                  />
                  <LabeledInput
                    label="Tool prefix"
                    value={importDraft.toolPrefix}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, toolPrefix: value } : current,
                      )
                    }
                  />
                  <SelectField
                    label="Global state"
                    value={importDraft.defaultGlobalState}
                    options={[
                      ["installed_disabled", "installed_disabled"],
                      ["globally_enabled", "globally_enabled"],
                    ]}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, defaultGlobalState: value } : current,
                      )
                    }
                  />
                  <SelectField
                    label="Trust policy"
                    value={importDraft.trustPolicy}
                    options={[
                      ["untrusted", "untrusted"],
                      ["trusted", "trusted"],
                    ]}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, trustPolicy: value } : current,
                      )
                    }
                  />
                  <SelectField
                    label="Approval policy"
                    value={importDraft.approvalPolicy}
                    options={[
                      ["direct", "direct"],
                      ["approval_required", "approval_required"],
                    ]}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, approvalPolicy: value } : current,
                      )
                    }
                  />
                  <SelectField
                    label="Roots policy"
                    value={importDraft.rootsPolicy}
                    options={[
                      ["enabled", "enabled"],
                      ["disabled", "disabled"],
                    ]}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, rootsPolicy: value } : current,
                      )
                    }
                  />
                </div>

                <div className="mt-4 grid gap-4 md:grid-cols-2">
                  <TextAreaField
                    label="Capability categories"
                    value={importDraft.capabilityCategoriesText}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, capabilityCategoriesText: value } : current,
                      )
                    }
                    placeholder="Comma separated categories"
                  />
                  <TextAreaField
                    label="Transport env placeholders"
                    value={importDraft.transportEnvText}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, transportEnvText: value } : current,
                      )
                    }
                    placeholder="KEY=value per line"
                  />
                </div>

                <div className="mt-4 grid gap-4 md:grid-cols-[1fr_auto]">
                  <TextAreaField
                    label="Exposed tools"
                    value={importDraft.exposedToolsText}
                    onChange={(value) =>
                      setImportDraft((current) =>
                        current ? { ...current, exposedToolsText: value } : current,
                      )
                    }
                    placeholder="Comma separated tool names"
                  />
                  <label className="flex items-center gap-3 rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm font-medium text-slate-700">
                    <input
                      type="checkbox"
                      checked={importDraft.defaultAllowlisted}
                      onChange={(event) =>
                        setImportDraft((current) =>
                          current
                            ? {
                                ...current,
                                defaultAllowlisted: event.target.checked,
                              }
                            : current,
                        )
                      }
                      className="h-4 w-4 rounded border-slate-300 text-slate-900 focus:ring-slate-400"
                    />
                    Default allowlisted
                  </label>
                </div>

                <PreviewList
                  title="Env requirements"
                  items={selectedPackage.envRequirements.map((field) => ({
                    label: field.key,
                    detail: field.description,
                  }))}
                  emptyLabel="No env requirements declared"
                />
                <PreviewList
                  title="Auth requirements"
                  items={selectedPackage.authRequirements.map((field) => ({
                    label: field.key,
                    detail: field.description,
                  }))}
                  emptyLabel="No auth requirements declared"
                />
                <PreviewList
                  title="Declared tools"
                  items={selectedPackage.declaredTools.map((tool) => ({
                    label: tool.title || tool.name,
                    detail: tool.description,
                  }))}
                  emptyLabel="No declared tool metadata"
                />
              </>
            ) : (
              <div className="rounded-2xl border border-dashed border-slate-200 bg-slate-50 px-4 py-5 text-sm text-slate-500">
                Select a catalog package to configure the import sheet.
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}

function buildImportDraft(pkg: McpCatalogPackage): CatalogImportDraft {
  return {
    serverId: pkg.packageId,
    displayName: pkg.displayName,
    description: pkg.description || "",
    toolPrefix: "",
    exposedToolsText: "",
    defaultAllowlisted: false,
    defaultGlobalState: "installed_disabled",
    trustPolicy: "untrusted",
    approvalPolicy: "direct",
    rootsPolicy: "enabled",
    capabilityCategoriesText: pkg.recommendedCapabilityCategories.join(", "),
    transportEnvText: buildEnvDraft(pkg),
  };
}

function buildEnvDraft(pkg: McpCatalogPackage): string {
  const lines = new Map<string, string>();
  for (const [key, value] of Object.entries(pkg.installTemplate?.transport.env || {})) {
    lines.set(key, value);
  }
  for (const field of [...pkg.envRequirements, ...pkg.authRequirements]) {
    if (!lines.has(field.key)) {
      lines.set(field.key, "");
    }
  }

  return Array.from(lines.entries())
    .map(([key, value]) => `${key}=${value}`)
    .join("\n");
}

function draftToRequest(
  pkg: McpCatalogPackage,
  draft: CatalogImportDraft,
): ManagedMcpCatalogImportRequest {
  return {
    providerId: pkg.providerId,
    packageId: pkg.packageId,
    serverId: draft.serverId,
    version: "latest",
    displayName: emptyToNull(draft.displayName),
    description: emptyToNull(draft.description),
    toolPrefix: emptyToNull(draft.toolPrefix),
    exposedTools: splitCsv(draft.exposedToolsText),
    defaultAllowlisted: draft.defaultAllowlisted,
    defaultGlobalState: draft.defaultGlobalState,
    trustPolicy: draft.trustPolicy,
    approvalPolicy: draft.approvalPolicy,
    rootsPolicy: draft.rootsPolicy,
    capabilityCategories: splitCsv(draft.capabilityCategoriesText),
    transportEnv: parseEnvLines(draft.transportEnvText),
  };
}

function splitCsv(value: string): string[] {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function splitLines(value: string): string[] {
  return value
    .split("\n")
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

function PreviewList({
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
