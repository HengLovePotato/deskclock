# Tutorial: your first hour with Deskclock

This walk-through takes you from an empty checkout to resolving a ticket inside its SLA. It uses
the demo workspace — **Kopi Kotak Support**, a coffee-subscription shop in Kuala Lumpur open
Monday to Friday 09:00–18:00 and Saturday 10:00–14:00.

## 1. Start Deskclock

```bash
docker compose up --build -d
docker compose run --rm api seed
```

Open <http://localhost:8080>. (No Docker? Follow [Run locally](HOW-TO.md#run-locally-for-development)
and use <http://localhost:5173>.)

## 2. Send a request as a customer

Open <http://localhost:8080/request> in a private window. Fill in your name, an email, a subject
like "Beans arrived stale" and a message, then **Send request**. Note the ticket number shown —
that's what the customer would quote.

## 3. Sign in as an agent

Back in the normal window, sign in as **aisyah@deskclock.test** with password
**deskclock-demo**. The dashboard shows:

- **Breached** and **At risk** counts. The seed always includes an urgent ticket that has gone
  three hours without a reply (urgent tickets run 24/7, so it's breached at any time of day).
- **First reply on time** and **Resolved on time** for the last 30 days.

## 4. Pick up your ticket

Click **Unassigned** in the sidebar and find your request (search `#<number>`). Open it. In the
**SLA** panel the first-response clock shows how much *business* time is left. If you sent the
request at night or on a Sunday, the deadline is measured from the next opening.

## 5. Reply and wait on the customer

Type a reply, choose **and set pending** next to the send button, and send. Watch the panel:

- **First response** turns **Met**, with the business minutes it took.
- **Resolution** turns **Paused** — waiting on the customer doesn't count against you.
- The ticket is now assigned to you, because replying to an unassigned ticket takes it.

## 6. The customer gets back to you

Switch to **Log customer message** and record what they said (as if they had phoned). The
ticket reopens and the resolution clock resumes with a later deadline: the paused time was
added back.

## 7. Resolve it

Reply once more and choose **and set resolved**. The resolution clock shows **Met** (or
**Missed**). The ticket now appears in the **Resolved** tab and will close automatically after
seven days unless the customer writes again.

## 8. Look at it as an admin

Sign out and sign in as **maya@deskclock.test**. Open **Settings**: change Saturday's hours or add
a holiday and every unclosed ticket's deadlines are recomputed immediately. **Reports** shows SLA
compliance by priority and by agent, and ticket volume per day.

Next: the [how-to guides](HOW-TO.md) for running tests and deploying, or
[Architecture](ARCHITECTURE.md) for how the clocks work.
