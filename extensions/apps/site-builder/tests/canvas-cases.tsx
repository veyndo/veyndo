/** Real sandboxed frame renders native components and sends no preview/cart/order commands. */
import {
  render,
  screen,
  fireEvent,
  within,
  waitFor,
  expect,
  it,
  vi,
} from "../../../../frontend/tests/unit/package-test-support";
import Canvas from "../studio/StorefrontCanvas";
it("renders native products in a static frame and emits only a local edit selection", async () => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  const request = vi
      .fn()
      .mockResolvedValue({ data: { brandName: "Actual brand" } }),
    onHome = vi.fn();
  render(
    <Canvas
      request={request}
      workspace="own-shop"
      channel="de"
      language="de-DE"
      device="mobile"
      products={[
        {
          id: "coat",
          name: "Actual coat",
          media: [
            { id: "image", url: "/media/demo/fashion/coat.png", view: "front" },
          ],
          price: 249,
          currency: "EUR",
        },
      ]}
      onHome={onHome}
    />,
  );
  const frame = screen.getByTitle("Vorschau") as HTMLIFrameElement;
  fireEvent.load(frame);
  await waitFor(() =>
    expect(
      within(frame.contentDocument!.body).getByText("Actual brand"),
    ).toBeVisible(),
  );
  expect(frame.getAttribute("sandbox")).toBe("allow-same-origin");
  expect(frame.getAttribute("src")).toBeNull();
  const doc = within(frame.contentDocument!.body);
  expect(doc.getAllByRole("img", { name: "Actual coat" })).toHaveLength(2);
  fireEvent.click(
    doc.getByRole("heading", { name: "Dein Stil. Ganz selbstverständlich." }),
  );
  expect(onHome).toHaveBeenCalledWith(
    expect.objectContaining({ title: "Dein Stil. Ganz selbstverständlich." }),
    "hero",
  );
  expect(request).toHaveBeenCalledWith("/store-api/company", undefined, "GET", {
    salesChannel: "de",
    locale: "de-DE",
  });
});
it("loads the logo of a private sandbox with the Studio login", async () => {
  const logo = "/store-api/company-logo/l1?shop=stage-1&channel=default";
  const asked = vi
    .fn()
    .mockResolvedValue(new Response(new Blob(["logo"]), { status: 200 }));
  vi.stubGlobal("fetch", asked);
  const copy = vi
    .spyOn(URL, "createObjectURL")
    .mockReturnValue("blob:private-logo");
  render(
    <Canvas
      request={vi
        .fn()
        .mockResolvedValue({ data: { brandName: "Own brand", logoUrl: logo } })}
      workspace="stage-1"
      channel="default"
      language="de-DE"
      device="desktop"
      products={[]}
      onHome={vi.fn()}
    />,
  );
  const frame = screen.getByTitle("Vorschau") as HTMLIFrameElement;
  fireEvent.load(frame);
  const doc = within(frame.contentDocument!.body);
  await waitFor(() =>
    expect(doc.getByRole("img", { name: "Own brand" })).toHaveAttribute(
      "src",
      "blob:private-logo",
    ),
  );
  // Without the login the server refuses the picture of a sandbox; shop and channel stay in the address.
  const [address, options] = asked.mock.calls.find(([url]) => url === logo)!;
  expect(address).toBe(logo);
  expect(new Headers(options.headers).get("x-tenant")).toBe("stage-1");
  copy.mockRestore();
});
