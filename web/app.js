import init, { html_report, claims_csv, lines_csv } from "./pkg/medicare_claims_sheet.js";

const $ = (id) => document.getElementById(id);
let text = "";
let name = "medicare-claims";

function render() {
  if (!text) return;
  $("report").innerHTML = html_report(text, $("from").value, $("to").value);
  const found = !$("report").querySelector(".warn[role=alert]");
  $("downloads").hidden = !found;
  $("status").textContent = found ? "Done. Your claims are below." : "No claims found in this file.";
}

function download(content, suffix) {
  const blob = new Blob([content], { type: "text/csv;charset=utf-8" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name + suffix;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

async function main() {
  await init();
  $("status").textContent = "Ready. Choose your Medicare.gov text file.";
  $("file").addEventListener("change", async () => {
    const f = $("file").files[0];
    if (!f) return;
    $("status").textContent = "Reading " + f.name + "…";
    name = f.name.replace(/\.[^.]*$/, "") || "medicare-claims";
    text = await f.text();
    render();
  });
  $("from").addEventListener("change", render);
  $("to").addEventListener("change", render);
  $("dl-claims").addEventListener("click", () =>
    download(claims_csv(text, $("from").value, $("to").value), "-claims.csv"));
  $("dl-lines").addEventListener("click", () =>
    download(lines_csv(text, $("from").value, $("to").value), "-service-lines.csv"));
  $("print").addEventListener("click", () => window.print());
}

main().catch((e) => {
  $("status").textContent = "Sorry, this page could not start in this browser: " + e;
});
