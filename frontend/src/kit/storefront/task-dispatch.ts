/** Rebind every intent to the host-owned plan. No transport, role, confirm flag or operation from an iframe. */
import {
  isOperation,
  invokeOperation,
  type OperationInputs,
} from "@veyndo/commerce-client/operations";
import {
  rejected,
  type Dispatch,
  type Outcome,
  type Surface,
} from "@veyndo/ui-headless";

export function taskDispatch(
  surface: Surface,
  send: (body: unknown) => Promise<unknown>,
  untrusted = false,
): Dispatch {
  const states = new Map(
    surface.tasks.map((task) => [task.id, task.initialState]),
  );
  const pending = new Set<string>();
  return async (command) => {
    const task = surface.tasks.find(
      (t) => t.id === command.taskId && t.instanceId === command.instanceId,
    );
    if (
      !task ||
      surface.missingBindings.length ||
      states.get(task.id) !== command.state ||
      pending.has(task.id)
    )
      return rejected;
    const action = task.actions.find(
      (a) => a.id === command.actionId && a.fromStates.includes(command.state),
    );
    const args = command.arguments;
    if (
      !action ||
      action.contract?.name !== action.operation ||
      !args ||
      typeof args !== "object" ||
      Array.isArray(args)
    )
      return rejected;
    const op = action.operation;
    const payload = JSON.stringify(args);
    if (payload.length > 32768) return rejected;
    if (
      (untrusted || action.requiresApproval) &&
      !window.confirm([surface.profileId, task.id, op, payload].join("\n"))
    )
      return rejected;
    pending.add(task.id);
    try {
      const transport = () =>
        send({
          profileId: surface.profileId,
          channel: surface.channel,
          taskId: task.id,
          state: command.state,
          actionId: action.id,
          arguments: args,
          confirm: action.requiresApproval,
        });
      // Runtime-installed operations outside the generated client are validated by the live task endpoint.
      const result = (
        isOperation(op)
          ? await invokeOperation(
              transport,
              op,
              args as OperationInputs[typeof op],
            )
          : await transport()
      ) as Outcome;
      if (result.status === "ok") {
        if (result.nextState !== action.toState) return rejected;
        states.set(task.id, result.nextState);
      } else if (
        ![
          "needsInput",
          "requiresApproval",
          "awaitingExternal",
          "conflict",
          "rejected",
        ].includes(result.status)
      )
        return rejected;
      return result;
    } catch {
      return rejected;
    } finally {
      pending.delete(task.id);
    }
  };
}
