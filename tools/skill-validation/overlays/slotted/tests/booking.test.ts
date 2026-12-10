import { submitBookingRequest } from "../src/booking";

test("smoke", () => {
  submitBookingRequest(1, 1);
});

test("race", () => {
  submitBookingRequest(7, 180);
});
