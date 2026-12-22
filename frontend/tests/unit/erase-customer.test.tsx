/** Erasing a customer needs the right to contact data and a confirmation, sends the current revision and leaves the profile; a refusal stays visible. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import CustomersManager from "../../../components/customers/ui/admin/customers/CustomersManager";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

const customer = {
  id: "account",
  email: "ada@example.test",
  revision: 7,
  active: true,
  customerNumber: "C-1",
  customerGroup: "consumer",
  profile: { name: "Ada Buyer" },
  company: null,
  orders: [],
};

const guest = {
  guest: true,
  email: customer.email,
  revision: 1,
  profile: { name: "Ada Guest" },
  company: null,
  orders: [],
};

function open(
  permissions: string[],
  erase = async () => ({ erased: true }),
  found: object = customer,
) {
  const request = vi.fn(
    async (path: string, _body?: unknown, method?: string) => {
      if (method === "DELETE") return erase();
      if (path === "/api/auth/access") return { permissions };
      if (path === "/store-api/checkout/options") return { countries: ["DE"] };
      if (
        path === `/api/merchant/customers/${encodeURIComponent(customer.email)}`
      )
        return structuredClone(found);
      return { elements: [], mainLocale: "en-GB" };
    },
  );
  const back = vi.fn();
  render(
    <CustomersManager
      request={request}
      initialEmail={customer.email}
      onEntityBack={back}
    />,
    { wrapper: LocaleProvider },
  );
  const erased = () =>
    request.mock.calls.filter(([, , method]) => method === "DELETE");
  return { back, erased };
}

const WRITER = ["customers.read", "customers.write"];

it("erases at the shown revision after a confirmation and leaves the profile", async () => {
  const user = userEvent.setup();
  const { back, erased } = open([...WRITER, "customers.pii"]);
  await user.click(
    await screen.findByRole("button", { name: "Erase customer" }),
  );
  const dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByText(/ada@example\.test/)).toBeInTheDocument();
  expect(
    within(dialog).getByText(/Orders and issued documents stay/),
  ).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(erased()).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Erase customer" }));
  await user.click(
    within(await screen.findByRole("dialog")).getByRole("button", {
      name: "Erase customer",
    }),
  );
  await waitFor(() => expect(back).toHaveBeenCalled());
  expect(erased()).toEqual([
    [`/api/merchant/customers/ada%40example.test`, { revision: 7 }, "DELETE"],
  ]);
});

it("erases a guest by the address of their orders and says that an account stays", async () => {
  const user = userEvent.setup();
  const { back, erased } = open([...WRITER, "customers.pii"], undefined, guest);
  await user.click(
    await screen.findByRole("button", { name: "Erase customer" }),
  );
  const dialog = await screen.findByRole("dialog");
  expect(
    within(dialog).getByText(/A customer account with this address stays/),
  ).toBeInTheDocument();
  await user.click(
    within(dialog).getByRole("button", { name: "Erase customer" }),
  );
  await waitFor(() => expect(back).toHaveBeenCalled());
  expect(erased()).toEqual([
    [`/api/merchant/customers/ada%40example.test`, { guest: true }, "DELETE"],
  ]);
});

it("shows why the shop refused and stays on the profile", async () => {
  const user = userEvent.setup();
  const { back } = open([...WRITER, "customers.pii"], async () => {
    throw new Error("This customer has a running subscription; end it first");
  });
  await user.click(
    await screen.findByRole("button", { name: "Erase customer" }),
  );
  await user.click(
    within(await screen.findByRole("dialog")).getByRole("button", {
      name: "Erase customer",
    }),
  );
  expect(await screen.findByText(/running subscription/)).toBeInTheDocument();
  expect(back).not.toHaveBeenCalled();
});

it("offers no erasure without the right to contact data", async () => {
  open(WRITER);
  await screen.findByRole("heading", { name: "Ada Buyer" });
  await screen.findByRole("button", { name: "Save" });
  expect(screen.queryByRole("button", { name: "Erase customer" })).toBeNull();
});
