import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  applyPromoApi,
  checkoutOrderApi,
  createAddressApi,
  fetchCheckoutSummaryApi,
  fetchLocationAreasApi,
  fetchLocationCitiesApi,
  fetchLocationRegionsApi,
} from "./checkout";
import { normalizeOrder } from "./orders";
import { clearTokens, setTokens } from "./tokens";

describe("order payment method labels, including legacy payments", () => {
  it.each([
    ["COD", "Cash on Delivery"],
    ["ESEWA", "eSewa"],
    ["KHALTI", "Khalti"],
    [" khalti ", "Khalti"],
  ])("normalizes %s for the receipt", (paymentMethod, expectedLabel) => {
    const order = normalizeOrder({
      id: "order-payment-method",
      payment_method: paymentMethod,
    });

    expect(order.paymentMethod).toBe(expectedLabel);
  });
});

describe("checkout & location API client", () => {
  beforeEach(() => {
    window.localStorage.clear();
    setTokens("user-acc", "user-ref");
  });

  afterEach(() => {
    clearTokens();
    vi.restoreAllMocks();
  });

  it("loads regions, cities, and areas from /api/locations/*", async () => {
    const fetchSpy = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({ success: true, data: [{ id: "reg-1", name: "Bagmati Province" }] }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({ success: true, data: [{ id: "cit-1", name: "Kathmandu" }] }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            success: true,
            data: [{ id: "area-1", name: "Baneshwor", delivery_fee: 100 }],
          }),
          { status: 200 },
        ),
      );

    const regions = await fetchLocationRegionsApi();
    expect(regions).toEqual([{ id: "reg-1", name: "Bagmati Province" }]);

    const cities = await fetchLocationCitiesApi("reg-1");
    expect(cities).toEqual([{ id: "cit-1", name: "Kathmandu", regionId: "reg-1" }]);

    const areas = await fetchLocationAreasApi("cit-1");
    expect(areas).toEqual([
      { id: "area-1", name: "Baneshwor", cityId: "cit-1", deliveryFee: 100 },
    ]);

    expect(fetchSpy).toHaveBeenCalledTimes(3);
  });

  it("creates saved address, validates promo, summarizes checkout, and places COD order", async () => {
    const fetchSpy = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            success: true,
            data: {
              id: "addr-1",
              full_name: "Sita Sharma",
              phone_number: "9841000000",
              region_name: "Bagmati Province",
              city_name: "Kathmandu",
              area_name: "Baneshwor",
              building_house_floor_street: "House 10",
              address_line: "House 10, Main Road",
              label: "HOME",
              delivery_fee: 100,
            },
          }),
          { status: 201 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            success: true,
            message: "Promo applied",
            data: { code: "SAVE10", discount_amount: 100 },
          }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            success: true,
            data: {
              items_total: 1000,
              tax_amount: 130,
              delivery_fee: 100,
              discount_amount: 100,
              grand_total: 1130,
            },
          }),
          { status: 200 },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            success: true,
            message: "Order placed successfully",
            data: {
              id: "ord-100",
              status: "pending",
              payment_method: "COD",
              subtotal_amount: 1000,
              tax_amount: 130,
              discount_amount: 100,
              total_amount: 1130,
              shipping_address: "Baneshwor, Kathmandu, Bagmati Province",
              items: [
                {
                  product_id: "p1",
                  product_name: "Air Fryer",
                  unit_price: 1000,
                  quantity: 1,
                  line_total: 1130,
                },
              ],
              history: [{ old_status: null, new_status: "pending", note: "Order placed via checkout" }],
            },
          }),
          { status: 201 },
        ),
      );

    const saved = await createAddressApi({
      full_name: "Sita Sharma",
      phone_number: "9841000000",
      building_house_floor_street: "House 10",
      address_line: "House 10, Main Road",
      region: "Bagmati Province",
      city: "Kathmandu",
      area: "Baneshwor",
    });
    expect(saved.id).toBe("addr-1");
    expect(saved.location.addressId).toBe("addr-1");

    const promo = await applyPromoApi({ code: "SAVE10", address_id: saved.id });
    expect(promo).toEqual({ code: "SAVE10", discountAmount: 100, message: "Promo applied" });

    const summary = await fetchCheckoutSummaryApi({
      address_id: saved.id,
      promo_code: "SAVE10",
    });
    expect(summary).toMatchObject({
      subtotalAmount: 1000,
      taxAmount: 130,
      deliveryFee: 100,
      discountAmount: 100,
      totalAmount: 1130,
    });

    const order = await checkoutOrderApi({
      address_id: saved.id,
      promo_code: "SAVE10",
      payment_method: "COD",
    });
    expect(order.id).toBe("ord-100");
    expect(order.paymentMethod).toBe("Cash on Delivery");
    expect(order.shipping).toBe(100);
    expect(order.discount).toBe(100);
    expect(order.total).toBe(1130);
    expect(fetchSpy).toHaveBeenCalledTimes(4);
  });
});
