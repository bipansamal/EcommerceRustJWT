import { useEffect, useMemo, useState } from "react";
import {
  type LocationArea,
  type LocationCity,
  type LocationRegion,
  createAddressApi,
  deleteAddressApi,
  fetchAddressesApi,
  fetchLocationAreasApi,
  fetchLocationCitiesApi,
  fetchLocationRegionsApi,
  isEndpointUnavailableError,
  updateAddressApi,
} from "../api/checkout";
import { getAccessToken, getRefreshToken } from "../api/tokens";
import { formatPrice } from "../format";
import { useAuthStore } from "../store/authStore";
import type {
  DeliveryAddressLabel,
  DeliveryLocation,
  SavedAddress,
} from "../types";
import {
  NEPAL_REGIONS,
  buildDeliveryLocation,
  calculateShippingFee,
  findRegionCityAreaByLabel,
  getDeliveryZone,
} from "../utils/shippingDistance";
import { MapPinIcon } from "./Icons";

const SAVED_ADDRESSES_PREFIX = "urbanmarket_saved_addresses_v2:";

function savedAddressKey(email: string | null): string {
  return email
    ? `${SAVED_ADDRESSES_PREFIX}${email.toLowerCase()}`
    : `${SAVED_ADDRESSES_PREFIX}guest`;
}

function readSavedAddresses(email: string | null): SavedAddress[] {
  try {
    const raw = window.localStorage.getItem(savedAddressKey(email));
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed) ? (parsed as SavedAddress[]) : [];
  } catch {
    return [];
  }
}

function writeSavedAddresses(
  email: string | null,
  addresses: SavedAddress[],
): void {
  try {
    window.localStorage.setItem(savedAddressKey(email), JSON.stringify(addresses));
  } catch {
    // Ignore storage quota errors.
  }
}

function hasSession(): boolean {
  return Boolean(getAccessToken() || getRefreshToken());
}

export function sanitizePhoneInput(raw: string): string {
  const cleaned = raw.replace(/[^\d+]/g, "");
  if (cleaned.startsWith("+")) {
    return `+${cleaned.slice(1).replace(/\+/g, "").slice(0, 15)}`;
  }
  return cleaned.replace(/\+/g, "").slice(0, 15);
}

interface DeliveryLocationPickerProps {
  value: DeliveryLocation | null;
  onChange: (location: DeliveryLocation) => void;
  forceEditing?: boolean;
  onEditingChange?: (editing: boolean) => void;
}

const inputClass =
  "w-full rounded border border-[#D5DCE6] bg-white px-3 py-2 text-xs text-[#0B2239] placeholder:text-[#94A3B8] focus:border-[#1167AA] focus:outline-none";

const selectClass =
  "w-full rounded border border-[#D5DCE6] bg-white px-3 py-2 text-xs text-[#0B2239] focus:border-[#1167AA] focus:outline-none disabled:bg-[#F4F7FA] disabled:text-[#94A3B8]";

const labelClass = "mb-1 block text-[11px] font-medium text-[#334155]";

export function DeliveryLocationPicker({
  value,
  onChange,
  forceEditing,
  onEditingChange,
}: DeliveryLocationPickerProps) {
  const currentUser = useAuthStore((s) => s.currentUser);
  const userEmail = currentUser?.email ?? null;
  const isSignedIn = Boolean(currentUser && hasSession());

  const [savedAddresses, setSavedAddresses] = useState<SavedAddress[]>(() =>
    readSavedAddresses(userEmail),
  );
  const [editing, setEditing] = useState<boolean>(() => !value?.addressLine);
  const [editingAddressId, setEditingAddressId] = useState<string | null>(
    () => value?.addressId ?? null,
  );
  const [savingAddress, setSavingAddress] = useState(false);

  const [remoteRegions, setRemoteRegions] = useState<LocationRegion[] | null>(null);
  const [remoteCities, setRemoteCities] = useState<LocationCity[] | null>(null);
  const [remoteAreas, setRemoteAreas] = useState<LocationArea[] | null>(null);

  const [fullName, setFullName] = useState(
    () => value?.fullName ?? currentUser?.name ?? "",
  );
  const [phone, setPhone] = useState(() => value?.phone ?? "");
  const [regionName, setRegionName] = useState(() => value?.region ?? "");
  const [cityName, setCityName] = useState(() => value?.city ?? "");
  const [areaName, setAreaName] = useState(() => value?.area ?? "");
  const [building, setBuilding] = useState(() => value?.building ?? "");
  const [landmark, setLandmark] = useState(() => value?.landmark ?? "");
  const [addressLine, setAddressLine] = useState(() => value?.addressLine ?? "");
  const [deliveryLabel, setDeliveryLabel] = useState<DeliveryAddressLabel>(
    () => value?.deliveryLabel ?? "HOME",
  );
  const [formError, setFormError] = useState<string | null>(null);

  // Load regions from /api/locations/regions (fallback cleanly to local Nepal catalog on 404)
  useEffect(() => {
    let active = true;
    fetchLocationRegionsApi()
      .then((list) => {
        if (!active || list.length === 0) return;
        setRemoteRegions(list);
        if (list.length === 1) {
          setRegionName((prev) => prev || list[0].name);
        }
      })
      .catch(() => {
        if (active) setRemoteRegions(null);
      });
    return () => {
      active = false;
    };
  }, []);

  // Load saved addresses from /api/addresses for authenticated users
  useEffect(() => {
    if (!isSignedIn) {
      setSavedAddresses(readSavedAddresses(userEmail));
      return;
    }

    let active = true;
    fetchAddressesApi()
      .then((list) => {
        if (!active) return;
        setSavedAddresses(list);
        if (!value?.addressId && list.length > 0) {
          const preferred = list[0];
          onChange(preferred.location);
          setEditingAddressId(preferred.id);
          setEditing(false);
        }
      })
      .catch((err) => {
        if (!active) return;
        if (isEndpointUnavailableError(err)) {
          setSavedAddresses(readSavedAddresses(userEmail));
        }
      });

    return () => {
      active = false;
    };
    // Only re-fetch when signed-in account changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isSignedIn, userEmail]);

  const regionOptions = useMemo<LocationRegion[]>(() => {
    if (remoteRegions && remoteRegions.length > 0) return remoteRegions;
    return NEPAL_REGIONS.map((r) => ({ id: r.id, name: r.name }));
  }, [remoteRegions]);

  const activeRegion = useMemo(
    () => regionOptions.find((r) => r.name === regionName),
    [regionOptions, regionName],
  );

  // Load cities for selected region when using backend locations
  useEffect(() => {
    if (!remoteRegions || !activeRegion) {
      setRemoteCities(null);
      return;
    }
    let active = true;
    fetchLocationCitiesApi(activeRegion.id)
      .then((list) => {
        if (!active) return;
        setRemoteCities(list);
        if (list.length === 1) {
          setCityName((prev) => prev || list[0].name);
        }
      })
      .catch(() => {
        if (active) setRemoteCities(null);
      });
    return () => {
      active = false;
    };
  }, [remoteRegions, activeRegion]);

  const cityOptions = useMemo<LocationCity[]>(() => {
    if (remoteCities && remoteCities.length > 0) return remoteCities;
    const reg = NEPAL_REGIONS.find((r) => r.name === regionName);
    return (reg?.cities ?? []).map((c) => ({
      id: c.id,
      name: c.name,
      regionId: reg?.id,
    }));
  }, [remoteCities, regionName]);

  const activeCity = useMemo(
    () => cityOptions.find((c) => c.name === cityName),
    [cityOptions, cityName],
  );

  // Load areas for selected city when using backend locations
  useEffect(() => {
    if (!remoteRegions || !activeCity) {
      setRemoteAreas(null);
      return;
    }
    let active = true;
    fetchLocationAreasApi(activeCity.id)
      .then((list) => {
        if (active) setRemoteAreas(list);
      })
      .catch(() => {
        if (active) setRemoteAreas(null);
      });
    return () => {
      active = false;
    };
  }, [remoteRegions, activeCity]);

  const areaOptions = useMemo<LocationArea[]>(() => {
    if (remoteAreas && remoteAreas.length > 0) return remoteAreas;
    const reg = NEPAL_REGIONS.find((r) => r.name === regionName);
    const cityObj = reg?.cities.find((c) => c.name === cityName);
    return (cityObj?.areas ?? []).map((a) => ({
      id: a.id,
      name: a.name,
      cityId: cityObj?.id,
      lat: a.lat,
      lng: a.lng,
    }));
  }, [remoteAreas, regionName, cityName]);

  useEffect(() => {
    if (forceEditing) {
      setEditing(true);
    }
  }, [forceEditing]);

  useEffect(() => {
    if (!fullName && currentUser?.name) {
      setFullName(currentUser.name);
    }
  }, [currentUser?.name, fullName]);

  useEffect(() => {
    if (!value) return;
    if (value.region && value.city && value.area) {
      setRegionName(value.region);
      setCityName(value.city);
      setAreaName(value.area);
      if (value.fullName) setFullName(value.fullName);
      if (value.phone) setPhone(value.phone);
      if (value.building) setBuilding(value.building);
      if (value.landmark) setLandmark(value.landmark);
      if (value.addressLine) setAddressLine(value.addressLine);
      if (value.deliveryLabel) setDeliveryLabel(value.deliveryLabel);
      if (value.addressId) setEditingAddressId(value.addressId);
      return;
    }

    const matched = findRegionCityAreaByLabel(value.label);
    if (matched) {
      setRegionName(matched.region);
      setCityName(matched.city);
      setAreaName(matched.area.name);
    }
  }, [value]);

  const setEditingState = (next: boolean) => {
    setEditing(next);
    onEditingChange?.(next);
  };

  const emitLocationForArea = (
    nextRegion: string,
    nextCity: string,
    nextAreaName: string,
    overrides?: {
      addressId?: string;
      fullName?: string;
      phone?: string;
      building?: string;
      landmark?: string;
      addressLine?: string;
      deliveryLabel?: DeliveryAddressLabel;
    },
  ) => {
    const regOpt = regionOptions.find((r) => r.name === nextRegion);
    const cityOpt = cityOptions.find((c) => c.name === nextCity);
    const areaOpt = areaOptions.find((a) => a.name === nextAreaName);
    const fallbackReg = NEPAL_REGIONS.find((r) => r.name === nextRegion);
    const fallbackCity = fallbackReg?.cities.find((c) => c.name === nextCity);
    const fallbackArea = fallbackCity?.areas.find((a) => a.name === nextAreaName);

    const targetAreaName = areaOpt?.name ?? fallbackArea?.name;
    if (!targetAreaName) return;

    const lat = areaOpt?.lat ?? fallbackArea?.lat ?? 27.7172;
    const lng = areaOpt?.lng ?? fallbackArea?.lng ?? 85.324;

    const addrLine = (overrides?.addressLine ?? addressLine).trim();
    const bldg = (overrides?.building ?? building).trim();
    const lmk = (overrides?.landmark ?? landmark).trim();
    const composedParts = [
      addrLine || bldg || null,
      lmk || null,
      targetAreaName,
      nextCity !== targetAreaName ? nextCity : null,
    ].filter(Boolean);

    onChange(
      buildDeliveryLocation(lat, lng, composedParts.join(", "), {
        addressId: overrides?.addressId ?? editingAddressId ?? undefined,
        regionId: regOpt?.id,
        cityId: cityOpt?.id,
        areaId: areaOpt?.id,
        deliveryFee: areaOpt?.deliveryFee,
        fullName: (overrides?.fullName ?? fullName).trim() || undefined,
        phone: (overrides?.phone ?? phone).trim() || undefined,
        region: nextRegion,
        city: nextCity,
        area: targetAreaName,
        building: bldg || undefined,
        landmark: lmk || undefined,
        addressLine: addrLine || undefined,
        deliveryLabel: overrides?.deliveryLabel ?? deliveryLabel,
      }),
    );
  };

  const handleRegionChange = (nextRegion: string) => {
    setRegionName(nextRegion);
    setCityName("");
    setAreaName("");
    setFormError(null);
  };

  const handleCityChange = (nextCity: string) => {
    setCityName(nextCity);
    setAreaName("");
    setFormError(null);
  };

  const handleAreaChange = (nextArea: string) => {
    setAreaName(nextArea);
    setFormError(null);
    emitLocationForArea(regionName, cityName, nextArea);
  };

  const handleApplySaved = (saved: SavedAddress) => {
    setEditingAddressId(saved.id);
    setFullName(saved.fullName);
    setPhone(saved.phone);
    setRegionName(saved.region);
    setCityName(saved.city);
    setAreaName(saved.area);
    setBuilding(saved.building);
    setLandmark(saved.landmark);
    setAddressLine(saved.addressLine);
    setDeliveryLabel(saved.tag);
    setFormError(null);
    onChange(saved.location);
    setEditingState(false);
  };

  const handleDeleteSaved = async (savedId: string) => {
    if (isSignedIn && !savedId.startsWith("addr-")) {
      try {
        await deleteAddressApi(savedId);
      } catch (err) {
        if (!isEndpointUnavailableError(err)) {
          setFormError(err instanceof Error ? err.message : "Could not delete address.");
          return;
        }
      }
    }
    const next = savedAddresses.filter((s) => s.id !== savedId);
    setSavedAddresses(next);
    writeSavedAddresses(userEmail, next);
    if (editingAddressId === savedId) {
      setEditingAddressId(null);
    }
  };

  const handleSaveAddress = async () => {
    const cleanName = fullName.trim();
    const cleanPhone = phone.trim();
    const cleanAddress = addressLine.trim() || building.trim();

    if (!cleanName) {
      setFormError("Please enter your full name.");
      return;
    }
    if (!cleanPhone || !/^\+?\d{7,15}$/.test(cleanPhone)) {
      setFormError("Please enter a valid 7 to 15 digit phone number.");
      return;
    }
    if (!regionName || !cityName || !areaName) {
      setFormError("Please choose your region, city, and area.");
      return;
    }
    if (!cleanAddress) {
      setFormError("Please enter your street or house address.");
      return;
    }

    const regOpt = regionOptions.find((r) => r.name === regionName);
    const cityOpt = cityOptions.find((c) => c.name === cityName);
    const areaOpt = areaOptions.find((a) => a.name === areaName);
    const fallbackArea = findRegionCityAreaByLabel(`${areaName}, ${cityName}, ${regionName}`)?.area;
    if (!areaOpt && !fallbackArea) {
      setFormError("Selected area is invalid. Please re-select your area.");
      return;
    }

    const displayLabel = [
      building.trim() || null,
      cleanAddress,
      landmark.trim() || null,
      areaName,
      cityName !== areaName ? cityName : null,
      regionName,
    ]
      .filter(Boolean)
      .join(", ");

    const lat = areaOpt?.lat ?? fallbackArea?.lat ?? 27.7172;
    const lng = areaOpt?.lng ?? fallbackArea?.lng ?? 85.324;

    if (isSignedIn) {
      setSavingAddress(true);
      try {
        const apiPayload = {
          full_name: cleanName,
          phone_number: cleanPhone,
          ...(regOpt?.id ? { region_id: regOpt.id } : {}),
          ...(cityOpt?.id ? { city_id: cityOpt.id } : {}),
          ...(areaOpt?.id ? { area_id: areaOpt.id } : {}),
          region: regionName,
          city: cityName,
          area: areaName,
          building_house_floor_street: building.trim() || cleanAddress,
          colony_suburb_locality_landmark: landmark.trim() || undefined,
          address_line: cleanAddress,
          label: deliveryLabel,
        };

        const savedRemote =
          editingAddressId && !editingAddressId.startsWith("addr-")
            ? await updateAddressApi(editingAddressId, apiPayload)
            : await createAddressApi(apiPayload);

        const nextSaved = [
          savedRemote,
          ...savedAddresses.filter((s) => s.id !== savedRemote.id),
        ].slice(0, 6);
        setSavedAddresses(nextSaved);
        setEditingAddressId(savedRemote.id);
        setFormError(null);
        onChange(savedRemote.location);
        setEditingState(false);
        setSavingAddress(false);
        return;
      } catch (err) {
        if (!isEndpointUnavailableError(err)) {
          setSavingAddress(false);
          setFormError(
            err instanceof Error ? err.message : "Could not save delivery address.",
          );
          return;
        }
      } finally {
        setSavingAddress(false);
      }
    }

    // Guest or fallback when /api/addresses is not deployed
    const loc = buildDeliveryLocation(lat, lng, displayLabel, {
      regionId: regOpt?.id,
      cityId: cityOpt?.id,
      areaId: areaOpt?.id,
      deliveryFee: areaOpt?.deliveryFee,
      fullName: cleanName,
      phone: cleanPhone,
      region: regionName,
      city: cityName,
      area: areaName,
      building: building.trim() || undefined,
      landmark: landmark.trim() || undefined,
      addressLine: cleanAddress,
      deliveryLabel,
    });

    const entry: SavedAddress = {
      id: `addr-${displayLabel.toLowerCase()}`,
      tag: deliveryLabel,
      fullName: cleanName,
      phone: cleanPhone,
      regionId: regOpt?.id,
      cityId: cityOpt?.id,
      areaId: areaOpt?.id,
      region: regionName,
      city: cityName,
      area: areaName,
      building: building.trim(),
      landmark: landmark.trim(),
      addressLine: cleanAddress,
      deliveryFee: areaOpt?.deliveryFee,
      location: loc,
    };

    const nextSaved = [
      entry,
      ...savedAddresses.filter((s) => s.id !== entry.id),
    ].slice(0, 4);
    setSavedAddresses(nextSaved);
    writeSavedAddresses(userEmail, nextSaved);
    setFormError(null);
    onChange(loc);
    setEditingState(false);
  };

  const fee =
    value?.deliveryFee !== undefined
      ? value.deliveryFee
      : value
        ? calculateShippingFee(value.distanceKm)
        : null;
  const zone = value ? getDeliveryZone(value.distanceKm) : null;

  return (
    <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-[#F1F5F9] pb-2.5">
        <div className="flex items-center gap-2">
          <MapPinIcon className="h-4 w-4 text-[#1167AA]" />
          <h3 className="text-sm font-bold text-[#0B2239]">Delivery Information</h3>
        </div>
        {!editing && value && (
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => {
                setEditingAddressId(null);
                setEditingState(true);
              }}
              className="text-xs font-semibold text-[#1167AA] hover:underline"
            >
              + New Address
            </button>
            <button
              type="button"
              onClick={() => setEditingState(true)}
              className="text-xs font-semibold text-[#1167AA] hover:underline"
            >
              Edit
            </button>
          </div>
        )}
      </div>

      {/* Saved Address Pills (HOME / OFFICE) */}
      {savedAddresses.length > 0 && (
        <div className="mb-3 flex flex-wrap items-center gap-1.5">
          <span className="text-[10px] font-bold uppercase tracking-wider text-[#607487]">
            Saved:
          </span>
          {savedAddresses.map((saved) => {
            const active =
              (Boolean(value?.addressId) && value?.addressId === saved.id) ||
              (value?.addressLine === saved.addressLine &&
                value?.deliveryLabel === saved.tag);
            return (
              <div
                key={saved.id}
                className={`inline-flex items-center rounded-md border text-[11px] font-semibold transition ${
                  active
                    ? "border-[#1167AA] bg-[#EEF5FC] text-[#1167AA]"
                    : "border-[#E2EAF1] bg-[#F4F7FA] text-[#334155] hover:border-[#1167AA]/50"
                }`}
              >
                <button
                  type="button"
                  onClick={() => handleApplySaved(saved)}
                  className="px-2.5 py-1"
                >
                  {saved.tag}: {saved.area}
                </button>
                <button
                  type="button"
                  onClick={() => void handleDeleteSaved(saved.id)}
                  aria-label={`Delete saved address ${saved.tag} ${saved.area}`}
                  className="border-l border-current/15 px-1.5 py-1 text-[10px] opacity-60 hover:opacity-100"
                >
                  ×
                </button>
              </div>
            );
          })}
        </div>
      )}

      {!editing && value ? (
        <div className="space-y-2 rounded-lg border border-[#CCE7D8] bg-[#F4FBF7] p-3 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="rounded bg-[#1167AA] px-2 py-0.5 text-[10px] font-bold text-white">
                {value.deliveryLabel ?? deliveryLabel}
              </span>
              <span className="font-bold text-[#0B2239]">
                {value.fullName || currentUser?.name || "Recipient"}
              </span>
              {value.phone && (
                <span className="font-medium text-[#475569]">{value.phone}</span>
              )}
            </div>
            <span className="font-bold text-[#0F8A4F]">
              Delivery Fee: {formatPrice(fee ?? 60)}
            </span>
          </div>
          <p className="text-xs leading-relaxed text-[#334155]">{value.label}</p>
          {zone && (
            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[#D8EFE2] pt-2 text-[11px]">
              <span className="font-semibold text-[#1167AA]">
                {zone.label} ({value.distanceKm} km from hub)
              </span>
              <span className="text-[#607487]">{zone.tierNote}</span>
            </div>
          )}
        </div>
      ) : (
        <div className="space-y-3.5">
          <div className="grid grid-cols-1 gap-x-4 gap-y-3 sm:grid-cols-2">
            {/* Row 1: Full name | Region */}
            <div>
              <label htmlFor="delivery-full-name" className={labelClass}>
                Full name
              </label>
              <input
                id="delivery-full-name"
                type="text"
                value={fullName}
                onChange={(e) => {
                  const val = e.target.value;
                  setFullName(val);
                  if (areaName) {
                    emitLocationForArea(regionName, cityName, areaName, {
                      fullName: val,
                    });
                  }
                }}
                placeholder="Enter your first and last name"
                className={inputClass}
              />
            </div>

            <div>
              <label htmlFor="delivery-region" className={labelClass}>
                Region
              </label>
              <select
                id="delivery-region"
                value={regionName}
                onChange={(e) => handleRegionChange(e.target.value)}
                className={selectClass}
              >
                <option value="">Please choose your region</option>
                {regionOptions.map((region) => (
                  <option key={region.id} value={region.name}>
                    {region.name}
                  </option>
                ))}
              </select>
            </div>

            {/* Row 2: Phone Number | City */}
            <div>
              <label htmlFor="delivery-phone" className={labelClass}>
                Phone Number
              </label>
              <input
                id="delivery-phone"
                type="tel"
                inputMode="tel"
                maxLength={16}
                pattern="^\+?\d{7,15}$"
                value={phone}
                onChange={(e) => {
                  const val = sanitizePhoneInput(e.target.value);
                  setPhone(val);
                  if (areaName) {
                    emitLocationForArea(regionName, cityName, areaName, {
                      phone: val,
                    });
                  }
                }}
                placeholder="e.g. 9841000000"
                className={inputClass}
              />
            </div>

            <div>
              <label htmlFor="delivery-city" className={labelClass}>
                City
              </label>
              <select
                id="delivery-city"
                value={cityName}
                disabled={!regionName}
                onChange={(e) => handleCityChange(e.target.value)}
                className={selectClass}
              >
                <option value="">
                  {regionName ? "Please choose your city" : "Select a region first"}
                </option>
                {cityOptions.map((city) => (
                  <option key={city.id} value={city.name}>
                    {city.name}
                  </option>
                ))}
              </select>
            </div>

            {/* Row 3: Building / House No / Floor / Street | Area */}
            <div>
              <label htmlFor="delivery-building" className={labelClass}>
                Building / House No / Floor / Street
              </label>
              <input
                id="delivery-building"
                type="text"
                value={building}
                onChange={(e) => {
                  const val = e.target.value;
                  setBuilding(val);
                  if (areaName) {
                    emitLocationForArea(regionName, cityName, areaName, {
                      building: val,
                    });
                  }
                }}
                placeholder="Please enter"
                className={inputClass}
              />
            </div>

            <div>
              <label htmlFor="delivery-area" className={labelClass}>
                Area
              </label>
              <select
                id="delivery-area"
                value={areaName}
                disabled={!cityName}
                onChange={(e) => handleAreaChange(e.target.value)}
                className={selectClass}
              >
                <option value="">
                  {cityName ? "Please choose your area" : "Select a city first"}
                </option>
                {areaOptions.map((area) => (
                  <option key={area.id} value={area.name}>
                    {area.name}
                  </option>
                ))}
              </select>
            </div>

            {/* Row 4: Colony / Suburb / Locality / Landmark | Address */}
            <div>
              <label htmlFor="delivery-landmark" className={labelClass}>
                Colony / Suburb / Locality / Landmark
              </label>
              <input
                id="delivery-landmark"
                type="text"
                value={landmark}
                onChange={(e) => {
                  const val = e.target.value;
                  setLandmark(val);
                  if (areaName) {
                    emitLocationForArea(regionName, cityName, areaName, {
                      landmark: val,
                    });
                  }
                }}
                placeholder="Please enter"
                className={inputClass}
              />
            </div>

            <div>
              <label htmlFor="delivery-address" className={labelClass}>
                Address
              </label>
              <input
                id="delivery-address"
                type="text"
                value={addressLine}
                onChange={(e) => {
                  const val = e.target.value;
                  setAddressLine(val);
                  if (areaName) {
                    emitLocationForArea(regionName, cityName, areaName, {
                      addressLine: val,
                    });
                  }
                }}
                placeholder="e.g. House 123, Main Road"
                className={inputClass}
              />
            </div>
          </div>

          {/* Delivery Label Toggle (OFFICE / HOME) + SAVE button */}
          <div className="flex flex-col gap-3 border-t border-[#F1F5F9] pt-3 sm:flex-row sm:items-end sm:justify-between">
            <div>
              <p className="mb-1.5 text-[11px] font-medium text-[#334155]">
                Select a label for effective delivery:
              </p>
              <div className="flex items-center gap-2.5" role="radiogroup" aria-label="Delivery address label">
                <button
                  type="button"
                  role="radio"
                  aria-checked={deliveryLabel === "OFFICE"}
                  onClick={() => {
                    setDeliveryLabel("OFFICE");
                    if (areaName) {
                      emitLocationForArea(regionName, cityName, areaName, {
                        deliveryLabel: "OFFICE",
                      });
                    }
                  }}
                  className={`inline-flex items-center gap-2 rounded border px-4 py-2 text-xs font-semibold transition ${
                    deliveryLabel === "OFFICE"
                      ? "border-[#1167AA] bg-[#EEF5FC] text-[#1167AA]"
                      : "border-[#D5DCE6] bg-white text-[#607487] hover:border-[#1167AA]/50"
                  }`}
                >
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" className="h-3.5 w-3.5" aria-hidden="true">
                    <rect x="3" y="7" width="18" height="13" rx="2" />
                    <path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
                  </svg>
                  <span>OFFICE</span>
                </button>

                <button
                  type="button"
                  role="radio"
                  aria-checked={deliveryLabel === "HOME"}
                  onClick={() => {
                    setDeliveryLabel("HOME");
                    if (areaName) {
                      emitLocationForArea(regionName, cityName, areaName, {
                        deliveryLabel: "HOME",
                      });
                    }
                  }}
                  className={`inline-flex items-center gap-2 rounded border px-4 py-2 text-xs font-semibold transition ${
                    deliveryLabel === "HOME"
                      ? "border-[#E11D48]/60 bg-[#FFF1F2] text-[#BE123C]"
                      : "border-[#D5DCE6] bg-white text-[#607487] hover:border-[#1167AA]/50"
                  }`}
                >
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" className="h-3.5 w-3.5" aria-hidden="true">
                    <path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1v-9.5Z" />
                  </svg>
                  <span>HOME</span>
                </button>
              </div>
            </div>

            <button
              type="button"
              disabled={savingAddress}
              onClick={() => void handleSaveAddress()}
              className="w-full rounded bg-[#1167AA] px-8 py-2.5 text-xs font-bold tracking-wide text-white transition hover:bg-[#064C7B] disabled:opacity-60 sm:w-auto"
            >
              {savingAddress ? "SAVING..." : "SAVE"}
            </button>
          </div>

          {formError && (
            <p role="alert" className="text-[11px] font-medium text-[#B42318]">
              {formError}
            </p>
          )}

          {value && fee !== null && zone && (
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#E2EAF1] bg-[#F4F7FA] px-3 py-2 text-[11px]">
              <span className="font-semibold text-[#0B2239]">
                {zone.label} ({value.distanceKm} km)
              </span>
              <span className="font-bold text-[#1167AA]">
                Delivery Fee: {formatPrice(fee)}
              </span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
