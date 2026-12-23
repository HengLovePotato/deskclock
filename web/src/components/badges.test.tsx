import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { clock } from "../test/fixtures";
import { PriorityBadge, SlaPill, StatusBadge } from "./badges";

describe("badges", () => {
  it("labels status and priority in words", () => {
    render(
      <>
        <StatusBadge status="pending" />
        <PriorityBadge priority="urgent" />
      </>,
    );
    expect(screen.getByText("Pending")).toBeInTheDocument();
    expect(screen.getByText("Urgent")).toBeInTheDocument();
  });

  it("never relies on colour alone for SLA state", () => {
    const now = new Date("2026-12-24T10:00:00Z");
    render(
      <SlaPill
        clock={clock({ state: "breached", due_at: "2026-12-24T09:00:00Z" })}
        label="Reply"
        now={now}
      />,
    );
    const pill = screen.getByTitle("Reply: Breached");
    expect(pill).toHaveTextContent("Reply");
    expect(pill).toHaveTextContent("overdue 1h");
  });
});
