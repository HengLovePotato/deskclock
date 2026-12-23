import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { clock, detail, maya, ticket } from "../test/fixtures";
import { mockApi, renderAt } from "../test/utils";
import { TicketDetailPage } from "./TicketDetailPage";

const common = {
  "GET /auth/session": { body: { user: maya } },
  "GET /users": {
    body: [
      {
        id: "u-maya",
        name: "Maya Rahman",
        email: "maya@deskclock.test",
        role: "admin",
        active: true,
        created_at: "",
        open_tickets: 1,
      },
    ],
  },
  "GET /canned-responses": {
    body: [
      {
        id: "cr1",
        title: "Ask for photo",
        body: "Could you send a photo?",
        created_by: null,
        created_by_name: null,
        updated_at: "",
      },
    ],
  },
};

describe("TicketDetailPage", () => {
  it("shows both SLA clocks with business time left", async () => {
    mockApi({ ...common, "GET /tickets/1042": { body: detail() } });
    renderAt(<TicketDetailPage />, { route: "/tickets/1042", path: "/tickets/:id" });
    expect(await screen.findByRole("heading", { name: /Grinder arrived/ })).toBeInTheDocument();
    expect(screen.getByTestId("clock-Resolution")).toHaveTextContent("4h 5m of business time left");
    expect(screen.getByTestId("clock-First response")).toHaveTextContent("met in 20m");
    expect(screen.getByText("The hopper has a crack down the side.")).toBeInTheDocument();
  });

  it("sends a reply with a canned response and sets pending", async () => {
    const calls = mockApi({
      ...common,
      "GET /tickets/1042": { body: detail() },
      "POST /tickets/1042/messages": {
        status: 201,
        body: detail({
          ticket: ticket({
            status: "pending",
            resolution: clock({ state: "paused", due_at: null }),
          }),
        }),
      },
    });
    renderAt(<TicketDetailPage />, { route: "/tickets/1042", path: "/tickets/:id" });
    const insert = await screen.findByLabelText("Insert canned response");
    await userEvent.selectOptions(insert, "cr1");
    expect(screen.getByLabelText("Reply")).toHaveValue("Could you send a photo?");
    await userEvent.selectOptions(screen.getByLabelText("Status after sending"), "pending");
    await userEvent.click(screen.getByRole("button", { name: "Send reply" }));
    await waitFor(() => expect(calls.some((c) => c.method === "POST")).toBe(true));
    expect(calls.find((c) => c.method === "POST")?.body).toEqual({
      kind: "reply",
      body: "Could you send a photo?",
      status: "pending",
    });
    expect(await screen.findByTestId("clock-Resolution")).toHaveTextContent("Paused");
    expect(screen.getByLabelText("Reply")).toHaveValue("");
  });

  it("explains transition errors from the API", async () => {
    mockApi({
      ...common,
      "GET /tickets/1042": { body: detail() },
      "POST /tickets/1042/status": {
        status: 409,
        body: {
          error: { code: "invalid_transition", message: "can't move a ticket from open to closed" },
        },
      },
    });
    renderAt(<TicketDetailPage />, { route: "/tickets/1042", path: "/tickets/:id" });
    await userEvent.click(await screen.findByRole("button", { name: "Mark resolved" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "can't move a ticket from open to closed",
    );
  });

  it("offers no composer on closed tickets", async () => {
    mockApi({
      ...common,
      "GET /tickets/1042": {
        body: detail({ ticket: ticket({ status: "closed" }), allowed_statuses: [] }),
      },
    });
    renderAt(<TicketDetailPage />, { route: "/tickets/1042", path: "/tickets/:id" });
    expect(await screen.findByText(/This ticket is closed/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Send reply" })).not.toBeInTheDocument();
  });
});
