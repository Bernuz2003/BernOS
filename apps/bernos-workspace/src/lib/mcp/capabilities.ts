const CAPABILITY_LABELS: Record<string, string> = {
  repository_hosting: "Repository Hosting",
  issue_tracker: "Issue Tracker",
  web_research: "Web Research",
  browser_automation: "Browser Automation",
  database_access: "Database Access",
  document_store: "Document Store",
  filesystem_extension: "Filesystem Extension",
  cloud_devops: "Cloud DevOps",
  package_registry: "Package Registry",
  communication: "Communication",
};

export function formatCapabilityCategoryLabel(category: string): string {
  return (
    CAPABILITY_LABELS[category] ??
    category
      .split("_")
      .filter(Boolean)
      .map((segment) => segment.charAt(0).toUpperCase() + segment.slice(1))
      .join(" ")
  );
}
