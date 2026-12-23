import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { clock, ticket } from "../test/fixtures";
import { mockApi, renderAt } from "../test/utils";
import { TicketsPage } from "./TicketsPage";

const page = (items = [ticket()]) => ({
  body: { items, total: items.length, page: 1, per_page: 25 },
});

describe("TicketsPage", () => {
  it("lists tickets with their SLA clock", async () => {
    mockApi({
      "GET /tickets": page([
        ticket({
          id: 1001,
          subject: "Charged twice",
          first_response: clock({ state: "breached", due_at: "2020-01-01T00:00:00Z" }),
        }),
      ]),
    });
    renderAt(<TicketsPage />, { route: "/tickets" });
    const table = await screen.findByRole("table");
    expect(within(table).getByText("Charged twice")).toBeInTheDocument();
    expect(within(table).getByTitle("Reply: Breached")).toBeInTheDocument();
    expect(screen.getByText(/1 ticket · all open/)).toBeInTheDocument();
  });

  it("maps queue tabs and search to API filters", async () => {
    const calls = mockApi({ "GET /tickets": page([]) });
    renderAt(<TicketsPage />, { route: "/tickets" });
    await screen.findByText("No tickets here");

    await userEvent.click(screen.getByRole("tab", { name: "Breached" }));
    await waitFor(() => expect(calls.at(-1)?.path).toContain("sla=breached"));

    await userEvent.click(screen.getByRole("tab", { name: "Mine" }));
    await waitFor(() => expect(calls.at(-1)?.path).toContain("assignee=me"));
    expect(calls.at(-1)?.path).toContain("status=new%2Copen%2Cpending");

    await userEvent.type(screen.getByLabelText("Search tickets"), "#1042{enter}");
    await waitFor(() => expect(calls.at(-1)?.path).toContain("q=%231042"));
  });

  it("opens the breached queue straight from the URL", async () => {
    const calls = mockApi({ "GET /tickets": page([]) });
    renderAt(<TicketsPage />, { route: "/tickets?view=at_risk&sort=created" });
    await screen.findByText("No tickets here");
    expect(calls[0]?.path).toContain("sla=at_risk");
    expect(calls[0]?.path).toContain("sort=created");
    expect(screen.getByRole("tab", { name: "At risk" })).toHaveAttribute("aria-selected", "true");
  });
});
