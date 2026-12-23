import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { maya } from "../test/fixtures";
import { mockApi, renderAt } from "../test/utils";
import { RequireAuth } from "./RequireAuth";

describe("RequireAuth", () => {
  it("sends visitors without a session to the sign-in page", async () => {
    mockApi({ "GET /auth/session": { body: { user: null } } });
    renderAt(<RequireAuth>secret</RequireAuth>, { route: "/tickets", path: "/tickets" });
    expect(await screen.findByText("elsewhere")).toBeInTheDocument();
    expect(screen.queryByText("secret")).not.toBeInTheDocument();
  });

  it("renders the page for signed-in users", async () => {
    mockApi({ "GET /auth/session": { body: { user: maya } } });
    renderAt(<RequireAuth>secret</RequireAuth>, { route: "/tickets", path: "/tickets" });
    expect(await screen.findByText("secret")).toBeInTheDocument();
  });
});
