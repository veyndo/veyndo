/** Studio route wrapper for the Modular Commerce Admin workspace. */
import ModularCommerceManager from "./ModularCommerceManager";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";

export default function ModularCommerceRoute() {
  const { request, token, environment, workspace } = useStudio();
  return (
    <ModularCommerceManager
      request={request}
      headers={{
        Authorization: `Bearer ${token}`,
        "x-tenant": environment || workspace,
      }}
    />
  );
}
