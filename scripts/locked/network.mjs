/** Runs inside the locked container and proves its isolation: no interface but loopback, and the kernel refuses a connection. */
import net from "node:net";
import os from "node:os";

export async function networkProbe() {
  const interfaces = Object.keys(os.networkInterfaces()).filter((name) => name !== "lo");
  const outcome = await new Promise((resolve) => {
    // 192.0.2.1 is reserved for documentation and belongs to nobody.
    const socket = net.connect({ host: "192.0.2.1", port: 80, timeout: 3000 });
    socket.once("connect", () => resolve("connected"));
    socket.once("timeout", () => resolve("timeout"));
    socket.once("error", (error) => resolve(error.code ?? "error"));
  });
  return { externalInterfaces: interfaces, connectOutcome: outcome, denied: interfaces.length === 0 && outcome === "ENETUNREACH" };
}
