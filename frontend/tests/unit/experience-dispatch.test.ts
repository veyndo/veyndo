/** Trust-boundary regressions for module-contributed actions and live permission changes. */
import { describe, expect, it, vi } from "vitest";
import type { Surface } from "@veyndo/ui-headless";
import { taskDispatch } from "../../src/kit/storefront";

const surface: Surface = {
  profileId: "workshop",
  profileVersion: "1.0.0",
  channel: "admin",
  missingBindings: [],
  tasks: [
    {
      id: "b.sample",
      instanceId: "b",
      pattern: "test",
      initialState: "open",
      goalKey: "title",
      locales: {},
      actions: [
        {
          id: "read",
          labelKey: "title",
          operation: "lab.measurement",
          requiresApproval: true,
          fromStates: ["open"],
          toState: "read",
          contract: {
            name: "lab.measurement",
            inputSchema: { type: "object" },
          },
        },
      ],
    },
  ],
};
const command = {
  taskId: "b.sample",
  instanceId: "b",
  actionId: "read",
  state: "open",
  arguments: { sensor: 3 },
};
const ok = {
  status: "ok",
  nextState: "read",
  data: { reading: 9 },
  receiptId: "lab-1",
};

describe("trusted task gateway", () => {
  it("admin_scope_revoked", async () => {
    const send = vi
      .fn()
      .mockRejectedValueOnce(Error("403"))
      .mockResolvedValueOnce(ok);
    const confirm = vi
      .spyOn(window, "confirm")
      .mockReturnValueOnce(false)
      .mockReturnValue(true);
    try {
      const dispatch = taskDispatch(surface, send, true);
      const injected = {
        ...command,
        channel: "storefront",
        confirm: true,
        operation: "lab.delete",
      };
      expect((await dispatch(injected)).status).toBe("rejected");
      expect(send).not.toHaveBeenCalled();
      expect((await dispatch(injected)).status).toBe("rejected");
      expect(await dispatch(command)).toEqual(ok);
      expect((await dispatch(command)).status).toBe("rejected");
      expect(send).toHaveBeenCalledTimes(2);
      expect(send).toHaveBeenCalledWith({
        profileId: "workshop",
        channel: "admin",
        taskId: "b.sample",
        state: "open",
        actionId: "read",
        arguments: { sensor: 3 },
        confirm: true,
      });
    } finally {
      confirm.mockRestore();
    }
  });
  it("blocks wrong instances, unbound actions and oversized input before prompting", async () => {
    const send = vi.fn();
    const dispatch = taskDispatch(surface, send, true);
    for (const diff of [
      { instanceId: "a" },
      { state: "read" },
      { taskId: "x" },
      { actionId: "approve" },
      { arguments: { foo: "x".repeat(32769) } },
    ]) {
      expect((await dispatch({ ...command, ...diff })).status).toBe("rejected");
    }
    expect(send).not.toHaveBeenCalled();
  });
});
