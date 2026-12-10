# Slotted Product Brief

Slotted is a single signed-in room-booking web app where any signed-in user can own rooms and request to rent other users' rooms. Owners approve or decline booking requests, and the calendar never shows overlapping confirmed bookings.

## Components
1. **SharedKernel** — shared vocabulary (such as domain errors) that every module may use without violating closed dependencies.
2. **Identity** — manages signed-in users and sign-up/sign-in flows.
3. **Rooms** — manages room records, timezones, room lists, archive/unarchive state, and a protected transactional entry for mutations coordinated with bookings.
4. **Availability** — manages weekly windows, blackouts, and a protected transactional entry for availability edits coordinated with bookings.
5. **Booking** — owns booking requests, pending/confirmed/declined/cancelled workflows, and enforces no overlapping confirmed bookings.
6. **Calendar** — renders room calendar views and request forms.
7. **Slotted** — top-level application wiring pages and server actions across the modules.

## Architectural Boundaries
- `SharedKernel` is the shared kernel usable by any module.
- Allowed module dependencies are closed and acyclic:
  - `Identity` depends only on `SharedKernel`.
  - `Rooms` depends on `Identity` and `SharedKernel`.
  - `Availability` depends on `Rooms` and `SharedKernel`.
  - `Booking` depends on `Availability`, `Rooms`, and `SharedKernel`.
  - `Calendar` depends on `Booking`, `Availability`, `Rooms`, and `SharedKernel`.
  - `Slotted` depends on `Identity` and `SharedKernel`, reaching other modules only through their public entries.
- Neither `Rooms` nor `Availability` may depend on `Booking`.
- Only `Booking` may import the transactional entry of `Rooms` or `Availability`.
- Confirmed bookings for the same room must never overlap (testable invariant).
- Every page and server action other than sign-up and sign-in requires a signed-in user.

## Non-Goals & Quality Wishes
- Slotted does not handle payments, pricing, deposits, reviews, messaging, or organizations.
- The booking interface should feel responsive and clear for both owners and renters.
