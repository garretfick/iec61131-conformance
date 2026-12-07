// A live view of GitHub Actions. The site and its exported evidence remain static.
document.addEventListener("DOMContentLoaded", async () => {
  const panels = document.querySelectorAll("[data-ci-status]");
  if (!panels.length) return;
  const endpoint = "https://api.github.com/repos/s-celles/iec61131-conformance/actions/workflows/ci.yml/runs?branch=main&per_page=20";
  const when = (value) => value ? new Date(value).toLocaleString(undefined, {timeZone: "UTC", dateStyle: "medium", timeStyle: "short"}) + " UTC" : "—";
  const state = (item) => item.status === "completed" ? (item.conclusion || "completed") : item.status.replaceAll("_", " ");
  try {
    const response = await fetch(endpoint, {headers: {Accept: "application/vnd.github+json"}});
    if (!response.ok) throw new Error(`GitHub API ${response.status}`);
    const data = await response.json();
    const run = data.workflow_runs?.find((item) => item.event !== "pull_request");
    if (!run) throw new Error("no main-branch run found");
    const jobsResponse = await fetch(`${run.jobs_url}?per_page=100`, {headers: {Accept: "application/vnd.github+json"}});
    if (!jobsResponse.ok) throw new Error(`GitHub API ${jobsResponse.status}`);
    const {jobs} = await jobsResponse.json();
    // RuSTy is intentionally skipped on ordinary pushes. On its page, find
    // the most recent scheduled or manually dispatched run that executed it.
    let lastRusty = null;
    if (Array.from(panels).some((panel) => panel.dataset.ciStatus === "RuSTy") &&
        jobs.some((job) => job.name.startsWith("RuSTy (") && job.conclusion === "skipped")) {
      try {
        const runs = await Promise.all(["schedule", "workflow_dispatch"].map(async (event) => {
          const response = await fetch(`${endpoint}&event=${event}`, {headers: {Accept: "application/vnd.github+json"}});
          if (!response.ok) return [];
          return (await response.json()).workflow_runs || [];
        }));
        const candidates = runs.flat().filter((item) => item.id !== run.id)
          .sort((a, b) => b.created_at.localeCompare(a.created_at));
        for (const candidate of candidates.slice(0, 5)) {
          const response = await fetch(`${candidate.jobs_url}?per_page=100`, {headers: {Accept: "application/vnd.github+json"}});
          if (!response.ok) break;
          const earlierJobs = (await response.json()).jobs || [];
          const job = earlierJobs.find((item) => item.name.startsWith("RuSTy (") && item.conclusion !== "skipped" && item.started_at);
          if (job) { lastRusty = job; break; }
        }
      } catch (_) { /* The latest run remains useful if historical lookup fails. */ }
    }
    for (const panel of panels) {
      panel.replaceChildren();
      const p = document.createElement("p");
      const a = document.createElement("a");
      a.href = run.html_url;
      a.textContent = `CI run #${run.run_number}`;
      p.append(a, `: ${state(run)} · started ${when(run.run_started_at || run.created_at)} · ${run.event} · commit ${run.head_sha.slice(0, 7)}.`);
      panel.append(p);
      const label = panel.dataset.ciStatus;
      const selected = label ? jobs.filter((job) => job.name.startsWith(label + " (")) : jobs;
      if (selected.length) {
        const list = document.createElement("ul");
        selected.forEach((job) => {
          const li = document.createElement("li");
          const link = document.createElement("a");
          link.href = job.html_url;
          link.textContent = job.name;
          li.append(link, `: ${state(job)}${job.started_at ? ` · started ${when(job.started_at)}` : ""}${job.completed_at ? ` · finished ${when(job.completed_at)}` : ""}`);
          list.append(li);
        });
        panel.append(list);
      }
      if (label === "RuSTy" && lastRusty) {
        const prior = document.createElement("p");
        const link = document.createElement("a");
        link.href = lastRusty.html_url;
        link.textContent = "Last non-skipped RuSTy job";
        prior.append(link, `: ${state(lastRusty)} · started ${when(lastRusty.started_at)}${lastRusty.completed_at ? ` · finished ${when(lastRusty.completed_at)}` : ""}.`);
        panel.append(prior);
      }
    }
  } catch (error) {
    panels.forEach((panel) => {
      panel.textContent = "Live CI status unavailable (network or GitHub API limit). See GitHub Actions for the latest run.";
    });
  }
});
