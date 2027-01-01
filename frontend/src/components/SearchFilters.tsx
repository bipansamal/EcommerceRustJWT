import type { SortOption } from "../types";

interface SearchFiltersProps {
  category: string;
  brand?: string;
  sortBy: SortOption;
  minPrice: string;
  maxPrice: string;
  inStockOnly: boolean;
  categories: string[];
  brands?: string[];
  hasActiveFilters?: boolean;
  onCategoryChange: (value: string) => void;
  onBrandChange?: (value: string) => void;
  onSortChange: (value: SortOption) => void;
  onMinPriceChange: (value: string) => void;
  onMaxPriceChange: (value: string) => void;
  onInStockChange: (value: boolean) => void;
  onResetFilters?: () => void;
  idPrefix?: string;
}

const fieldClass =
  "w-full rounded-lg border border-[#E2EAF1] bg-white px-3 py-2 text-xs text-[#0B2239] transition focus:border-[#1167AA] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#1167AA]/15";

const PRICE_PRESETS = [
  { label: "Under Rs. 5,000", min: "", max: "5000" },
  { label: "Rs. 5,000 - 20,000", min: "5000", max: "20000" },
  { label: "Above Rs. 20,000", min: "20000", max: "" },
];

export function SearchFilters({
  category,
  brand = "",
  sortBy,
  minPrice,
  maxPrice,
  inStockOnly,
  categories,
  brands = [],
  hasActiveFilters = false,
  onCategoryChange,
  onBrandChange,
  onSortChange,
  onMinPriceChange,
  onMaxPriceChange,
  onInStockChange,
  onResetFilters,
  idPrefix = "",
}: SearchFiltersProps) {
  const cid = (name: string) => (idPrefix ? `${idPrefix}-${name}` : name);

  return (
    <form
      aria-label="Filter products"
      onSubmit={(e) => e.preventDefault()}
      className="space-y-5 rounded-xl border border-[#E2EAF1] bg-white p-5"
    >
      <div className="flex items-center justify-between border-b border-[#E2EAF1] pb-3">
        <h3 className="text-sm font-bold text-[#0B2239]">Filters</h3>
        {hasActiveFilters && onResetFilters && (
          <button
            type="button"
            onClick={onResetFilters}
            className="text-xs font-semibold text-[#1167AA] hover:underline"
          >
            Reset
          </button>
        )}
      </div>

      {/* Category */}
      <div className="space-y-2">
        <label
          htmlFor={cid("category")}
          className="block text-[11px] font-semibold uppercase tracking-wide text-[#607487]"
        >
          Category
        </label>
        <select
          id={cid("category")}
          value={category}
          onChange={(e) => onCategoryChange(e.target.value)}
          className={fieldClass}
        >
          <option value="">All categories</option>
          {categories.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </select>
      </div>

      {/* Brand (rendered only when real brands exist in catalog) */}
      {brands.length > 0 && onBrandChange && (
        <div className="space-y-2 border-t border-[#F4F7FA] pt-4">
          <label
            htmlFor={cid("brand")}
            className="block text-[11px] font-semibold uppercase tracking-wide text-[#607487]"
          >
            Brand
          </label>
          <select
            id={cid("brand")}
            value={brand}
            onChange={(e) => onBrandChange(e.target.value)}
            className={fieldClass}
          >
            <option value="">All brands</option>
            {brands.map((b) => (
              <option key={b} value={b}>
                {b}
              </option>
            ))}
          </select>
        </div>
      )}

      {/* Price Range */}
      <div className="space-y-3 border-t border-[#F4F7FA] pt-4">
        <p className="text-[11px] font-semibold uppercase tracking-wide text-[#607487]">
          Price Range (Rs.)
        </p>
        <div className="grid grid-cols-2 gap-2">
          <div>
            <label htmlFor={cid("min-price")} className="sr-only">
              Minimum price (Rs.)
            </label>
            <input
              id={cid("min-price")}
              type="number"
              min="0"
              inputMode="numeric"
              placeholder="Min"
              value={minPrice}
              onChange={(e) => onMinPriceChange(e.target.value)}
              className={fieldClass}
            />
          </div>
          <div>
            <label htmlFor={cid("max-price")} className="sr-only">
              Maximum price (Rs.)
            </label>
            <input
              id={cid("max-price")}
              type="number"
              min="0"
              inputMode="numeric"
              placeholder="Max"
              value={maxPrice}
              onChange={(e) => onMaxPriceChange(e.target.value)}
              className={fieldClass}
            />
          </div>
        </div>

        <ul className="space-y-1 pt-0.5">
          {PRICE_PRESETS.map((preset) => {
            const active = minPrice === preset.min && maxPrice === preset.max;
            return (
              <li key={preset.label}>
                <button
                  type="button"
                  onClick={() => {
                    onMinPriceChange(preset.min);
                    onMaxPriceChange(preset.max);
                  }}
                  className={`flex w-full items-center gap-2 rounded-md py-1 text-left text-xs transition ${
                    active
                      ? "font-semibold text-[#1167AA]"
                      : "text-[#607487] hover:text-[#0B2239]"
                  }`}
                >
                  <span
                    aria-hidden="true"
                    className={`h-1.5 w-1.5 rounded-full ${
                      active ? "bg-[#1167AA]" : "bg-[#E2EAF1]"
                    }`}
                  />
                  {preset.label}
                </button>
              </li>
            );
          })}
        </ul>
      </div>

      {/* Availability */}
      <div className="border-t border-[#F4F7FA] pt-4">
        <p className="mb-2.5 text-[11px] font-semibold uppercase tracking-wide text-[#607487]">
          Availability
        </p>
        <label className="inline-flex cursor-pointer items-center gap-2.5 text-xs font-medium text-[#0B2239]">
          <input
            type="checkbox"
            checked={inStockOnly}
            onChange={(e) => onInStockChange(e.target.checked)}
            className="h-4 w-4 rounded border-[#E2EAF1] accent-[#1167AA]"
          />
          <span>In stock only</span>
        </label>
      </div>

      {/* Sort By */}
      <div className="space-y-2 border-t border-[#F4F7FA] pt-4">
        <label
          htmlFor={cid("sort")}
          className="block text-[11px] font-semibold uppercase tracking-wide text-[#607487]"
        >
          Sort by
        </label>
        <select
          id={cid("sort")}
          value={sortBy}
          onChange={(e) => onSortChange(e.target.value as SortOption)}
          className={fieldClass}
        >
          <option value="featured">Recommended</option>
          <option value="price-asc">Price: Low to High</option>
          <option value="price-desc">Price: High to Low</option>
          <option value="newest">Newest</option>
          <option value="rating">Highest Rated</option>
        </select>
      </div>
    </form>
  );
}
