// MEMORY GUARD (2026-11-27) — replaces FIXED file-size refusals in the tools (512 MB / 256 MB / 200 MB / 64 MB …: invented numbers). Several
// tools still load a file whole; on this machine a file larger than the AVAILABLE memory crashes the session (OOM — found live). So a file is
// refused ONLY when it cannot fit in the memory available now (/proc/meminfo MemAvailable), and the error names streaming / chunking as the
// fix. Where MemAvailable cannot be read the file is accepted (no invented number). CAPLESS_HANDLING_REVIEW tracks each tool's streaming port.
import fs from "node:fs";

export function memAvailableBytes() {
  try { const m = fs.readFileSync("/proc/meminfo", "utf8").match(/MemAvailable:\s+(\d+) kB/); return m ? Number(m[1]) * 1024 : null; } catch { return null; }
}

/** Throws only when `size` bytes cannot fit in the memory available now. `what` names the tool for the message. */
export function assertFitsInMemory(size, what) {
  const avail = memAvailableBytes();
  if (avail !== null && size > avail) throw new Error(`${what}: the file is ${size} bytes and only ${avail} bytes of memory are available — this tool still loads files whole and needs STREAMING / chunked reading (CAPLESS_HANDLING_REVIEW), not a smaller file`);
}
