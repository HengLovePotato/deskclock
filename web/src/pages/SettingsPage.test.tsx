import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { BusinessDay } from "../api/types";
import { mockApi, renderAt } from "../test/utils";
import { BusinessHoursSection } from "./SettingsPage";

const week: BusinessDay[] = [0, 1, 2, 3, 4, 5, 6].map((weekday) =>
  weekday < 5
    ? { weekday, opens: "09:00", closes: "17:00" }
    : { weekday, opens: null, closes: null },
);

describe("BusinessHoursSection", () => {
  it("opens a closed day and saves the whole week", async () => {
    const calls = mockApi({
      "GET /settings/business-hours": { body: { days: week } },
      "PUT /settings/business-hours": ({ body }) => ({ body }),
    });
    renderAt(<BusinessHoursSection admin />);
    await userEvent.click(await screen.findByRole("checkbox", { name: "Sunday" }));
    expect(screen.getByLabelText("Sunday opens")).toHaveValue("09:00");
    await userEvent.click(screen.getByRole("button", { name: "Save hours" }));
    await waitFor(() => expect(calls.some((c) => c.method === "PUT")).toBe(true));
    const sent = calls.find((c) => c.method === "PUT")?.body as { days: BusinessDay[] };
    expect(sent.days).toHaveLength(7);
    expect(sent.days[6]).toEqual({ weekday: 6, opens: "09:00", closes: "17:00" });
    expect(await screen.findByText("Saved")).toBeInTheDocument();
  });

  it("shows per-day validation errors", async () => {
    mockApi({
      "GET /settings/business-hours": { body: { days: week } },
      "PUT /settings/business-hours": {
        status: 422,
        body: {
          error: {
            code: "validation_failed",
            message: "x",
            fields: { "days[0].closes": "must be after the opening time" },
          },
        },
      },
    });
    renderAt(<BusinessHoursSection admin />);
    await userEvent.click(await screen.findByRole("button", { name: "Save hours" }));
    expect(await screen.findByText("must be after the opening time")).toBeInTheDocument();
  });

  it("is read-only for agents", async () => {
    mockApi({ "GET /settings/business-hours": { body: { days: week } } });
    renderAt(<BusinessHoursSection admin={false} />);
    expect(await screen.findByRole("checkbox", { name: "Monday" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Save hours" })).not.toBeInTheDocument();
  });
});
