import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { maya } from "../test/fixtures";
import { mockApi, renderAt } from "../test/utils";
import { LoginPage } from "./LoginPage";

describe("LoginPage", () => {
  it("shows the API's message when the credentials are wrong", async () => {
    mockApi({
      "GET /auth/session": { body: { user: null } },
      "POST /auth/login": {
        status: 422,
        body: {
          error: {
            code: "validation_failed",
            message: "x",
            fields: { email: "email or password is incorrect" },
          },
        },
      },
    });
    renderAt(<LoginPage />, { route: "/login" });
    await userEvent.type(await screen.findByLabelText("Email"), "maya@deskclock.test");
    await userEvent.type(screen.getByLabelText("Password"), "nope");
    await userEvent.click(screen.getByRole("button", { name: "Sign in" }));
    expect(await screen.findByText("email or password is incorrect")).toBeInTheDocument();
    expect(screen.getByLabelText("Email")).toHaveAttribute("aria-invalid", "true");
  });

  it("signs in and leaves the page", async () => {
    const calls = mockApi({
      "GET /auth/session": { body: { user: null } },
      "POST /auth/login": { body: maya },
    });
    renderAt(<LoginPage />, { route: "/login", path: "/login" });
    await userEvent.type(await screen.findByLabelText("Email"), "maya@deskclock.test");
    await userEvent.type(screen.getByLabelText("Password"), "deskclock-demo");
    await userEvent.click(screen.getByRole("button", { name: "Sign in" }));
    await waitFor(() => expect(screen.getByText("elsewhere")).toBeInTheDocument());
    expect(calls.find((c) => c.method === "POST")?.body).toEqual({
      email: "maya@deskclock.test",
      password: "deskclock-demo",
    });
  });
});
