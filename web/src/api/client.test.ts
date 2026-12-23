import { describe, expect, it, vi } from "vitest";
import { ApiError, api, qs } from "./client";

function stubFetch(status: number, body?: unknown) {
  const fn = vi.fn(
    async () => new Response(body === undefined ? null : JSON.stringify(body), { status }),
  );
  vi.stubGlobal("fetch", fn);
  return fn;
}

describe("api", () => {
  it("sends the CSRF header and JSON body on writes only", async () => {
    const fn = stubFetch(200, { ok: true });
    await api("POST", "/customers", { name: "A" });
    await api("GET", "/customers");
    const [postUrl, post] = fn.mock.calls[0] as unknown as [string, RequestInit];
    const [, get] = fn.mock.calls[1] as unknown as [string, RequestInit];
    expect(postUrl).toBe("/api/v1/customers");
    expect(post.headers).toMatchObject({
      "X-Deskclock-CSRF": "1",
      "Content-Type": "application/json",
    });
    expect(post.body).toBe('{"name":"A"}');
    expect(get.headers).not.toHaveProperty("X-Deskclock-CSRF");
  });

  it("turns error envelopes into ApiError with field messages", async () => {
    stubFetch(422, {
      error: {
        code: "validation_failed",
        message: "some fields are invalid",
        fields: { email: "bad" },
      },
    });
    const err = await api("POST", "/customers", {}).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err).toMatchObject({ status: 422, code: "validation_failed", fields: { email: "bad" } });
  });

  it("returns undefined for 204", async () => {
    stubFetch(204);
    await expect(api("DELETE", "/customers/x")).resolves.toBeUndefined();
  });

  it("reports network failures", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Promise.reject(new TypeError("offline"))),
    );
    await expect(api("GET", "/tickets")).rejects.toMatchObject({ status: 0, code: "network" });
  });
});

describe("qs", () => {
  it("skips empty values", () => {
    expect(qs({ q: "", page: 2, sla: undefined, status: "new,open" })).toBe(
      "?page=2&status=new%2Copen",
    );
    expect(qs({})).toBe("");
  });
});
