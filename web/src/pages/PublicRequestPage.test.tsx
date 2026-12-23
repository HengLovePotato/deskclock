import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockApi, renderAt } from "../test/utils";
import { PublicRequestPage } from "./PublicRequestPage";

describe("PublicRequestPage", () => {
  it("submits a request and shows the ticket number", async () => {
    const calls = mockApi({
      "GET /public/workspace": { body: { name: "Kopi Kotak Support", intake_enabled: true } },
      "POST /public/requests": { status: 201, body: { ticket_id: 1077 } },
    });
    renderAt(<PublicRequestPage />, { route: "/request" });
    expect(await screen.findByText("Kopi Kotak Support")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Your name"), "Grace Lim");
    await userEvent.type(screen.getByLabelText("Email"), "grace@example.com");
    await userEvent.type(screen.getByLabelText("Subject"), "Missing beans");
    await userEvent.type(screen.getByLabelText("Message"), "My bag was empty.");
    await userEvent.click(screen.getByRole("button", { name: "Send request" }));
    expect(await screen.findByText("#1077")).toBeInTheDocument();
    expect(screen.getByText(/Thanks, Grace/)).toBeInTheDocument();
    expect(calls.at(-1)?.body).toEqual({
      name: "Grace Lim",
      email: "grace@example.com",
      subject: "Missing beans",
      message: "My bag was empty.",
    });
  });

  it("explains when the form is closed", async () => {
    mockApi({ "GET /public/workspace": { body: { name: "Acme", intake_enabled: false } } });
    renderAt(<PublicRequestPage />);
    expect(await screen.findByText("The request form is closed.")).toBeInTheDocument();
  });
});
