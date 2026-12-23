import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { DailyVolume } from "./ReportsPage";

const daily = [
  { day: "2026-12-22", created: 3, resolved: 1 },
  { day: "2026-12-23", created: 0, resolved: 4 },
];

describe("DailyVolume", () => {
  it("has a legend, a hover readout and a table view", async () => {
    render(<DailyVolume daily={daily} />);
    expect(screen.getByText("created")).toBeInTheDocument();
    const day = screen.getByLabelText(/: 0 created, 4 resolved/);
    await userEvent.hover(day);
    expect(screen.getByRole("tooltip")).toHaveTextContent("4 resolved");
    await userEvent.click(screen.getByRole("button", { name: "Show table" }));
    expect(screen.getAllByRole("row")).toHaveLength(3);
  });
});
