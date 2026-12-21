const statusEl = document.getElementById("status");

function setStatus(msg) {
  statusEl.textContent = msg;
}

function downloadBlob(blob, filename) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

async function loadSysinfo() {
  try {
    const res = await fetch("/api/sysinfo");
    const hw = await res.json();
    const badges = document.getElementById("hw-badges");
    badges.innerHTML = [
      `${hw.os_name} (${hw.architecture} / ${hw.pointer_width_bits}-bit)`,
      `${hw.cpu_brand} (${hw.physical_cores}C/${hw.logical_cores}T)`,
      `RAM: ${hw.available_ram_mb}/${hw.total_ram_mb} MB`,
      `GPU: ${(hw.gpus || []).join(", ")}`,
      `FFmpeg: ${hw.ffmpeg_available ? "OK" : "Missing"}`
    ].map((t) => `<span class="badge">${t}</span>`).join("");
  } catch (err) {
    document.getElementById("hw-badges").textContent = "Hardware info unavailable";
  }
}

document.getElementById("btn-img2pdf").addEventListener("click", async () => {
  const files = document.getElementById("img-files").files;
  if (!files.length) return setStatus("Select at least one image.");
  const fd = new FormData();
  fd.append("page_size", document.getElementById("pdf-page-size").value);
  fd.append("margin", document.getElementById("pdf-margin").value);
  for (const f of files) fd.append("file", f);
  setStatus("Converting images to PDF...");
  const res = await fetch("/api/img2pdf", { method: "POST", body: fd });
  if (!res.ok) return setStatus(`Error: ${await res.text()}`);
  downloadBlob(await res.blob(), "converted.pdf");
  setStatus("PDF downloaded.");
});

document.getElementById("btn-pdf-merge").addEventListener("click", async () => {
  const files = document.getElementById("pdf-merge-files").files;
  if (!files.length) return setStatus("Select at least two PDFs to merge.");
  const fd = new FormData();
  for (const f of files) fd.append("file", f);
  setStatus("Merging PDFs...");
  const res = await fetch("/api/pdf-merge", { method: "POST", body: fd });
  if (!res.ok) return setStatus(`Error: ${await res.text()}`);
  downloadBlob(await res.blob(), "merged.pdf");
  setStatus("Merged PDF downloaded.");
});

document.getElementById("btn-pdf-split").addEventListener("click", async () => {
  const file = document.getElementById("pdf-split-file").files[0];
  if (!file) return setStatus("Select a PDF to split.");
  const mode = document.getElementById("pdf-split-mode").value;
  const spec = document.getElementById("pdf-split-spec").value;
  const fd = new FormData();
  fd.append("file", file);
  fd.append("mode", mode);
  if (mode === "chunk") fd.append("chunk", spec || "2");
  if (mode === "ranges") fd.append("ranges", spec);
  setStatus("Splitting PDF...");
  const res = await fetch("/api/pdf-split", { method: "POST", body: fd });
  const text = await res.text();
  document.getElementById("pdf-split-out").textContent = res.ok
    ? JSON.stringify(JSON.parse(text), null, 2)
    : `Error: ${text}`;
  setStatus(res.ok ? "PDF split complete." : "Split failed.");
});

document.getElementById("btn-doc2pdf").addEventListener("click", async () => {
  const file = document.getElementById("doc-file").files[0];
  if (!file) return setStatus("Select a document first.");
  const fd = new FormData();
  fd.append("file", file);
  setStatus("Converting document to PDF...");
  const res = await fetch("/api/doc2pdf", { method: "POST", body: fd });
  if (!res.ok) return setStatus(`Error: ${await res.text()}`);
  downloadBlob(await res.blob(), "document.pdf");
  setStatus("Document PDF downloaded.");
});

document.getElementById("btn-vid2aud").addEventListener("click", async () => {
  const file = document.getElementById("vid-file").files[0];
  if (!file) return setStatus("Select a video file first.");
  const format = document.getElementById("aud-format").value;
  const fd = new FormData();
  fd.append("file", file);
  fd.append("format", format);
  fd.append("bitrate", document.getElementById("aud-bitrate").value);
  fd.append("encoder", document.getElementById("aud-encoder").value);
  setStatus("Extracting audio via FFmpeg...");
  const res = await fetch("/api/vid2aud", { method: "POST", body: fd });
  if (!res.ok) return setStatus(`Error: ${await res.text()}`);
  downloadBlob(await res.blob(), `audio.${format}`);
  setStatus("Audio extracted.");
});

document.getElementById("btn-img2ico").addEventListener("click", async () => {
  const file = document.getElementById("ico-file").files[0];
  if (!file) return setStatus("Select an image for ICO conversion.");
  const fd = new FormData();
  fd.append("file", file);
  fd.append("sizes", document.getElementById("ico-sizes").value);
  fd.append("quality", document.getElementById("ico-quality").value);
  setStatus("Generating multi-size ICO...");
  const res = await fetch("/api/img2ico", { method: "POST", body: fd });
  if (!res.ok) return setStatus(`Error: ${await res.text()}`);
  downloadBlob(await res.blob(), "icon.ico");
  setStatus("ICO downloaded.");
});

document.getElementById("btn-img2svg").addEventListener("click", async () => {
  const file = document.getElementById("svg-file").files[0];
  if (!file) return setStatus("Select an image for SVG conversion.");
  const fd = new FormData();
  fd.append("file", file);
  fd.append("mode", document.getElementById("svg-mode").value);
  fd.append("max_width", document.getElementById("svg-width").value);
  setStatus("Generating SVG code...");
  const res = await fetch("/api/img2svg", { method: "POST", body: fd });
  const text = await res.text();
  if (!res.ok) return setStatus(`Error: ${text}`);
  document.getElementById("svg-out").textContent = text.slice(0, 4000);
  downloadBlob(new Blob([text], { type: "image/svg+xml" }), "converted.svg");
  setStatus("SVG code generated and downloaded.");
});

document.getElementById("btn-inspect").addEventListener("click", async () => {
  const file = document.getElementById("inspect-file").files[0];
  if (!file) return setStatus("Select a file to inspect.");
  const fd = new FormData();
  fd.append("file", file);
  setStatus("Analyzing file in C++20...");
  const res = await fetch("/api/inspect", { method: "POST", body: fd });
  const text = await res.text();
  document.getElementById("inspect-out").textContent = res.ok
    ? JSON.stringify(JSON.parse(text), null, 2)
    : `Error: ${text}`;
  setStatus("Inspection complete.");
});

loadSysinfo();
