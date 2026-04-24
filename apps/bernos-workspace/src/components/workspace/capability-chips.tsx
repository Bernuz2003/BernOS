import { formatCapabilityCategoryLabel } from "../../lib/mcp/capabilities";

interface CapabilityChipsProps {
  categories: string[] | null;
  emptyLabel?: string;
  compact?: boolean;
}

export function CapabilityChips({
  categories,
  emptyLabel = "Native tools only",
  compact = false,
}: CapabilityChipsProps) {
  if (categories === null) {
    return null;
  }

  if (categories.length === 0) {
    return (
      <span
        className={`rounded-full border border-slate-200 bg-white px-3 py-1 font-semibold uppercase tracking-[0.16em] text-slate-500 ${
          compact ? "text-[10px]" : "text-[11px]"
        }`}
      >
        {emptyLabel}
      </span>
    );
  }

  return (
    <>
      {categories.map((category) => (
        <span
          key={category}
          className={`rounded-full border border-sky-200 bg-sky-50 px-3 py-1 font-semibold uppercase tracking-[0.16em] text-sky-700 ${
            compact ? "text-[10px]" : "text-[11px]"
          }`}
        >
          {formatCapabilityCategoryLabel(category)}
        </span>
      ))}
    </>
  );
}
