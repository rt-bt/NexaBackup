import type { BackupProgressEvent, BackupRun } from "@/types/nexa";

export interface BrowserFileEntry {
  file: File;
  relativePath: string;
}

/**
 * Computes SHA-256 hex digest for a Blob/File using Web Crypto API.
 */
async function sha256Hex(buffer: ArrayBuffer): Promise<string> {
  const hashBuffer = await crypto.subtle.digest("SHA-256", buffer);
  return Array.from(new Uint8Array(hashBuffer))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/**
 * Creates a standard POSIX USTAR archive Blob from selected files + verification manifest.
 */
function buildTarBlob(entries: { name: string; data: Uint8Array }[]): Blob {
  const blocks: Uint8Array[] = [];
  const encoder = new TextEncoder();

  for (const entry of entries) {
    const cleanName = entry.name.replace(/^\/+/, "").slice(0, 99);
    const header = new Uint8Array(512);

    // File name (0..100)
    header.set(encoder.encode(cleanName), 0);
    // File mode (100..108)
    header.set(encoder.encode("0000644\0"), 100);
    // Owner/Group ID (108..124)
    header.set(encoder.encode("0000000\0"), 108);
    header.set(encoder.encode("0000000\0"), 116);
    // File size in octal (124..136)
    const sizeOctal = entry.data.length.toString(8).padStart(11, "0") + "\0";
    header.set(encoder.encode(sizeOctal), 124);
    // Mtime (136..148)
    const mtime = Math.floor(Date.now() / 1000)
      .toString(8)
      .padStart(11, "0") + "\0";
    header.set(encoder.encode(mtime), 136);
    // Checksum placeholder spaces (148..156)
    header.set(encoder.encode("        "), 148);
    // Typeflag '0' (regular file)
    header[156] = 48;
    // USTAR magic
    header.set(encoder.encode("ustar\0"), 257);
    header.set(encoder.encode("00"), 263);

    // Calculate header checksum
    let sum = 0;
    for (let i = 0; i < 512; i++) sum += header[i];
    const chk = sum.toString(8).padStart(6, "0") + "\0 ";
    header.set(encoder.encode(chk), 148);

    blocks.push(header);
    blocks.push(entry.data);

    const remainder = entry.data.length % 512;
    if (remainder !== 0) {
      blocks.push(new Uint8Array(512 - remainder));
    }
  }

  // Two 512-byte zero blocks mark end of archive
  blocks.push(new Uint8Array(1024));
  return new Blob(blocks as BlobPart[], { type: "application/x-tar" });
}

export async function executeBrowserBackup(
  jobId: string,
  jobName: string,
  files: File[],
  verify: boolean,
  onProgress: (evt: BackupProgressEvent) => void
): Promise<{ run: BackupRun; archiveBlob: Blob; filename: string }> {
  const runId = crypto.randomUUID();
  const startedAt = new Date().toISOString();
  const totalFiles = files.length;
  const totalBytes = files.reduce((acc, f) => acc + f.size, 0);

  let processedFiles = 0;
  let transferredBytes = 0;
  let verifiedFiles = 0;
  const startedMs = performance.now();

  const tarEntries: { name: string; data: Uint8Array }[] = [];
  const manifestFiles: { path: string; size: number; sha256: string }[] = [];

  for (const file of files) {
    const relPath =
      (file as File & { webkitRelativePath?: string }).webkitRelativePath || file.name;
    const buf = await file.arrayBuffer();
    const hash = verify ? await sha256Hex(buf) : "";

    tarEntries.push({ name: relPath, data: new Uint8Array(buf) });
    manifestFiles.push({ path: relPath, size: file.size, sha256: hash });

    processedFiles += 1;
    transferredBytes += file.size;
    if (verify) verifiedFiles += 1;

    const elapsedSec = Math.max((performance.now() - startedMs) / 1000, 0.01);
    onProgress({
      run_id: runId,
      job_id: jobId,
      job_name: jobName,
      status: "running",
      current_file: relPath,
      total_files: totalFiles,
      processed_files: processedFiles,
      skipped_files: 0,
      failed_files: 0,
      total_bytes: totalBytes,
      transferred_bytes: transferredBytes,
      speed_bytes_per_sec: Math.round(transferredBytes / elapsedSec),
      percent: totalBytes > 0 ? (transferredBytes / totalBytes) * 100 : 100,
    });
  }

  const manifestJson = JSON.stringify(
    {
      product: "NexaBackup Web/Mobile",
      job_id: jobId,
      job_name: jobName,
      created_at: startedAt,
      file_count: processedFiles,
      total_bytes: transferredBytes,
      files: manifestFiles,
    },
    null,
    2
  );
  tarEntries.push({
    name: "nexabackup-manifest.json",
    data: new TextEncoder().encode(manifestJson),
  });

  const archiveBlob = buildTarBlob(tarEntries);
  const safeName = jobName.replace(/[^a-zA-Z0-9_-]+/g, "_");
  const filename = `${safeName}-${startedAt.slice(0, 10)}.tar`;

  const run: BackupRun = {
    id: runId,
    job_id: jobId,
    job_name: jobName,
    status: "completed",
    started_at: startedAt,
    finished_at: new Date().toISOString(),
    total_files: totalFiles,
    processed_files: processedFiles,
    skipped_files: 0,
    failed_files: 0,
    total_bytes: totalBytes,
    transferred_bytes: transferredBytes,
    verified_files: verifiedFiles,
    error_message: null,
  };

  return { run, archiveBlob, filename };
}
