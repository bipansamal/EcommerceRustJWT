import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  type AdminImageItem,
  buildProductsCsv,
  createAdminProduct,
  deleteAdminImage,
  deleteAdminProduct,
  fetchAdminDashboard,
  fetchAdminImages,
  fetchAdminProductsPage,
  parseProductsCsv,
  updateAdminProduct,
  uploadAdminImage,
} from "../api/admin";
import { formatPrice } from "../format";
import { useAuthStore } from "../store/authStore";
import { useOrderStore } from "../store/orderStore";
import type { Product } from "../types";
import { AdminOrdersTab } from "./AdminOrdersTab";
import { AdminTaxTab } from "./AdminTaxTab";
import { CheckIcon, CloseIcon, SearchIcon } from "./Icons";
import { getEntityHighlight } from "../utils/entityHighlights";
import {
  type ProductSpecEntry,
  serializeProductDetails,
  splitSpecLine,
} from "../utils/productDetails";

interface AdminPanelProps {
  initialTab?: AdminTab;
  onBackToStore: () => void;
  onNotify: (message: string) => void;
}

export type AdminTab = "products" | "orders" | "tax" | "media";
type ActiveFilter = "all" | "active" | "inactive";
type AdminSort = "newest" | "oldest" | "price_asc" | "price_desc" | "name_asc" | "name_desc";

const inputClass =
  "mt-1 w-full rounded-xl border border-[#c9d8e8] bg-white px-3.5 py-2 text-sm text-[#12233a] placeholder:text-[#8b99ab] focus:border-[#0072bc] focus:outline-none focus-visible:ring-2 focus-visible:ring-[#0072bc]/25";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function AdminPanel({ initialTab = "products", onBackToStore, onNotify }: AdminPanelProps) {
  const queryClient = useQueryClient();
  const currentUser = useAuthStore((s) => s.currentUser);
  const openAuthModal = useAuthStore((s) => s.openAuthModal);
  const signOut = useAuthStore((s) => s.signOut);
  const adminOrders = useOrderStore((s) => s.adminOrders);
  const fetchAdminOrders = useOrderStore((s) => s.fetchAdminOrders);
  const pendingOrdersCount = adminOrders.filter(
    (o) => (o.status ?? "pending") === "pending",
  ).length;

  useEffect(() => {
    void fetchAdminOrders({ page: 1, limit: 10 });
  }, [fetchAdminOrders]);

  const [tab, setTab] = useState<AdminTab>(initialTab);

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);
  const [search, setSearch] = useState("");
  const [categoryFilter, setCategoryFilter] = useState("");
  const [activeFilter, setActiveFilter] = useState<ActiveFilter>("all");
  const [inStockOnly, setInStockOnly] = useState(false);
  const [sort, setSort] = useState<AdminSort>("newest");
  const [page, setPage] = useState(1);
  const [viewMode, setViewMode] = useState<"list" | "board">("list");
  const [sidebarOpen, setSidebarOpen] = useState(false);

  // Create / Edit product form state
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingId, setEditingId] = useState<number | string | null>(null);
  const [name, setName] = useState("");
  const [price, setPrice] = useState("");
  const [stock, setStock] = useState("10");
  const [category, setCategory] = useState("");
  const [sku, setSku] = useState("");
  const [brand, setBrand] = useState("");
  const [description, setDescription] = useState("");
  const [highlights, setHighlights] = useState<string[]>([""]);
  const [specRows, setSpecRows] = useState<ProductSpecEntry[]>([{ label: "", value: "" }]);
  const [warranty, setWarranty] = useState("");
  const [deliveryInfo, setDeliveryInfo] = useState("");
  const [imageUrl, setImageUrl] = useState("");
  const [imageFile, setImageFile] = useState<File | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [isActive, setIsActive] = useState(true);
  const [prodTaxEnabled, setProdTaxEnabled] = useState<boolean>(true);
  const [prodTaxType, setProdTaxType] = useState("VAT");
  const [prodTaxPct, setProdTaxPct] = useState("");
  const [prodPriceIncludesTax, setProdPriceIncludesTax] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | string | null>(null);
  const [exportingCsv, setExportingCsv] = useState(false);
  const [importingCsv, setImportingCsv] = useState(false);
  const [importSummary, setImportSummary] = useState<{
    imported: number;
    errors: string[];
  } | null>(null);
  const [mediaError, setMediaError] = useState<string | null>(null);

  const isAdmin = currentUser?.role === "admin";

  useEffect(() => {
    if (!imageFile) {
      setPreviewUrl(null);
      return;
    }
    const url = URL.createObjectURL(imageFile);
    setPreviewUrl(url);
    return () => URL.revokeObjectURL(url);
  }, [imageFile]);

  const dashboardQuery = useQuery({
    queryKey: ["admin-dashboard"],
    queryFn: fetchAdminDashboard,
    enabled: isAdmin,
  });

  const productsQuery = useQuery({
    queryKey: [
      "admin-products",
      { page, search, categoryFilter, activeFilter, inStockOnly, sort },
    ],
    queryFn: () =>
      fetchAdminProductsPage({
        page,
        limit: 12,
        search: search.trim() || undefined,
        category: categoryFilter || undefined,
        is_active:
          activeFilter === "all" ? undefined : activeFilter === "active",
        in_stock: inStockOnly ? true : undefined,
        sort,
      }),
    enabled: isAdmin,
  });

  const imagesQuery = useQuery({
    queryKey: ["admin-uploads"],
    queryFn: fetchAdminImages,
    enabled: isAdmin && (tab === "media" || editorOpen),
  });

  const invalidateAll = () => {
    void queryClient.invalidateQueries({ queryKey: ["admin-dashboard"] });
    void queryClient.invalidateQueries({ queryKey: ["admin-products"] });
    void queryClient.invalidateQueries({ queryKey: ["admin-uploads"] });
    void queryClient.invalidateQueries({ queryKey: ["products"] });
    void queryClient.invalidateQueries({ queryKey: ["categories"] });
  };

  const resetForm = () => {
    setEditingId(null);
    setName("");
    setPrice("");
    setStock("10");
    setCategory("");
    setSku("");
    setBrand("");
    setDescription("");
    setHighlights([""]);
    setSpecRows([{ label: "", value: "" }]);
    setWarranty("");
    setDeliveryInfo("");
    setImageUrl("");
    setImageFile(null);
    setIsActive(true);
    setProdTaxEnabled(true);
    setProdTaxType("VAT");
    setProdTaxPct("");
    setProdPriceIncludesTax(false);
    setFormError(null);
  };

  const openCreateForm = (prefillImageUrl?: string) => {
    resetForm();
    if (prefillImageUrl) setImageUrl(prefillImageUrl);
    setTab("products");
    setEditorOpen(true);
  };

  const openEditForm = (product: Product) => {
    setEditingId(product.id);
    setName(product.name);
    setPrice(String(product.price));
    setStock(String(product.stock ?? 0));
    setCategory(product.category);
    setSku(product.sku ?? "");
    setBrand(product.brand ?? "");
    setDescription(product.description);
    setHighlights(
      product.highlights && product.highlights.length > 0 ? product.highlights : [""],
    );
    setSpecRows(
      product.specs && product.specs.length > 0
        ? product.specs.map(splitSpecLine)
        : [{ label: "", value: "" }],
    );
    setWarranty(product.warranty ?? "");
    setDeliveryInfo(product.deliveryInfo ?? "");
    setImageUrl(product.image.startsWith("data:") ? "" : product.image);
    setImageFile(null);
    setIsActive(product.isActive ?? true);
    setProdTaxEnabled(product.taxEnabled ?? true);
    setProdTaxType(product.taxType ?? "VAT");
    setProdTaxPct(product.taxPercentage !== undefined ? String(product.taxPercentage) : "");
    setProdPriceIncludesTax(product.priceIncludesTax ?? false);
    setFormError(null);
    setEditorOpen(true);
  };

  const serializedDescription = serializeProductDetails({
    summary: description,
    brand,
    highlights,
    specs: specRows,
    warranty,
    deliveryInfo,
  });

  const saveProductMutation = useMutation({
    mutationFn: async () => {
      const parsedPrice = Number(price);
      const parsedStock = Number(stock);
      if (!name.trim()) throw new Error("Product name is required.");
      if (!category.trim()) throw new Error("Category is required.");
      if (!Number.isFinite(parsedPrice) || parsedPrice <= 0) {
        throw new Error("Price must be greater than 0.");
      }
      if (!Number.isFinite(parsedStock) || parsedStock < 0) {
        throw new Error("Stock cannot be negative.");
      }
      if (serializedDescription.length > 5000) {
        throw new Error("Combined description & specifications exceed the 5,000-character backend limit.");
      }
      const parsedTaxPct = prodTaxPct.trim() ? Number(prodTaxPct) : undefined;
      if (parsedTaxPct !== undefined && (!Number.isFinite(parsedTaxPct) || parsedTaxPct < 0 || parsedTaxPct > 100)) {
        throw new Error("Tax percentage must be between 0 and 100.");
      }

      const payload = {
        name: name.trim(),
        price: parsedPrice,
        stock: Math.floor(parsedStock),
        category: category.trim(),
        description: serializedDescription,
        sku: sku.trim() || undefined,
        is_active: isActive,
        image_url: imageUrl.trim() || undefined,
        imageFile,
        ...(parsedTaxPct !== undefined
          ? {
              tax_enabled: prodTaxEnabled,
              tax_type: prodTaxType.trim() || "VAT",
              tax_percentage: parsedTaxPct,
              price_includes_tax: prodPriceIncludesTax,
            }
          : prodTaxEnabled === false
            ? { tax_enabled: false }
            : {}),
      };

      if (editingId !== null) {
        return updateAdminProduct(editingId, payload);
      }
      return createAdminProduct(payload);
    },
    onSuccess: (saved) => {
      invalidateAll();
      onNotify(
        editingId !== null
          ? `Updated "${saved.name}".`
          : `Created "${saved.name}".`,
      );
      setEditorOpen(false);
      resetForm();
    },
    onError: (err) => {
      setFormError(err instanceof Error ? err.message : "Unable to save product.");
    },
  });

  const toggleActiveMutation = useMutation({
    mutationFn: ({ id, nextActive }: { id: number | string; nextActive: boolean }) =>
      updateAdminProduct(id, { is_active: nextActive }),
    onSuccess: (updated) => {
      invalidateAll();
      onNotify(
        updated.isActive
          ? `"${updated.name}" is now active on the storefront.`
          : `"${updated.name}" is now hidden from the storefront.`,
      );
    },
    onError: (err) => {
      onNotify(err instanceof Error ? err.message : "Unable to update product status.");
    },
  });

  const deleteProductMutation = useMutation({
    mutationFn: (id: number | string) => deleteAdminProduct(id),
    onSuccess: () => {
      setConfirmDeleteId(null);
      invalidateAll();
      onNotify("Product deleted.");
    },
    onError: (err) => {
      onNotify(err instanceof Error ? err.message : "Unable to delete product.");
    },
  });

  const uploadImageMutation = useMutation({
    mutationFn: (file: File) => uploadAdminImage(file),
    onSuccess: (uploaded) => {
      setMediaError(null);
      void queryClient.invalidateQueries({ queryKey: ["admin-uploads"] });
      onNotify(`Uploaded "${uploaded.filename}".`);
    },
    onError: (err) => {
      setMediaError(err instanceof Error ? err.message : "Image upload failed.");
    },
  });

  const deleteImageMutation = useMutation({
    mutationFn: (id: string) => deleteAdminImage(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["admin-uploads"] });
      onNotify("Image deleted from library.");
    },
    onError: (err) => {
      setMediaError(err instanceof Error ? err.message : "Unable to delete image.");
    },
  });

  if (!isAdmin) {
    return (
      <main className="mx-auto flex w-full max-w-2xl flex-1 items-center justify-center px-4 py-16">
        <div className="w-full rounded-2xl border border-[#e3e9f0] bg-white p-8 text-center shadow-sm">
          <p className="text-xs font-bold uppercase tracking-widest text-[#0072bc]">
            Restricted Workspace
          </p>
          <h1 className="mt-2 text-2xl font-bold text-[#12233a]">
            Admin access required
          </h1>
          <p className="mt-2 text-sm text-[#5b6b80]">
            {currentUser
              ? `You are currently signed in as ${currentUser.email} (${currentUser.role ?? "user"}). Sign in with an admin account to manage products and media.`
              : "Please sign in with an administrator account to access the UrbanMarket Admin Panel."}
          </p>
          <div className="mt-6 flex flex-wrap justify-center gap-3">
            <button
              type="button"
              onClick={() =>
                openAuthModal({
                  mode: "signin",
                  reason: "Sign in with an admin account to open the Admin Panel.",
                })
              }
              className="rounded-full bg-[#0072bc] px-5 py-2.5 text-sm font-semibold text-white hover:bg-[#0b4f99]"
            >
              Sign in as Admin
            </button>
            <button
              type="button"
              onClick={onBackToStore}
              className="rounded-full border border-[#c9d8e8] bg-white px-5 py-2.5 text-sm font-semibold text-[#12233a] hover:border-[#12233a]"
            >
              Back to Storefront
            </button>
          </div>
        </div>
      </main>
    );
  }

  const stats = dashboardQuery.data?.stats;
  const adminProducts = productsQuery.data?.products ?? [];
  const pagination = productsQuery.data?.pagination;
  const existingCategories = Array.from(
    new Set(adminProducts.map((p) => p.category).filter(Boolean)),
  ).sort();
  const effectivePreview = previewUrl || imageUrl.trim() || null;

  const copyImageUrl = async (img: AdminImageItem) => {
    try {
      await navigator.clipboard.writeText(img.image_url);
      onNotify("Copied image URL to clipboard.");
    } catch {
      onNotify(`Image URL: ${img.image_url}`);
    }
  };

  const handleExportCsv = async () => {
    if (exportingCsv) return;
    setExportingCsv(true);
    try {
      const allRows: Product[] = [];
      let currentPage = 1;
      let totalPages = 1;

      do {
        const res = await fetchAdminProductsPage({
          page: currentPage,
          limit: 100,
          search: search.trim() || undefined,
          category: categoryFilter || undefined,
          is_active:
            activeFilter === "all" ? undefined : activeFilter === "active",
          in_stock: inStockOnly ? true : undefined,
          sort,
        });
        allRows.push(...res.products);
        totalPages = res.pagination.total_pages || 1;
        currentPage += 1;
      } while (currentPage <= totalPages);

      const csv = buildProductsCsv(allRows);
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      const today = new Date().toISOString().slice(0, 10);
      link.href = url;
      link.download = `urbanmarket-products-${today}.csv`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
      onNotify(`Exported ${allRows.length} products to CSV.`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Failed to export CSV.");
    } finally {
      setExportingCsv(false);
    }
  };

  const handleImportCsv = async (file: File) => {
    if (importingCsv) return;
    setImportingCsv(true);
    setImportSummary(null);
    try {
      const text = await file.text();
      const { rows, errors: parseErrors } = parseProductsCsv(text);
      const errors = [...parseErrors];
      let imported = 0;

      for (const row of rows) {
        try {
          await createAdminProduct(row);
          imported += 1;
        } catch (err) {
          const msg = err instanceof Error ? err.message : "Failed to create product";
          errors.push(`"${row.name}": ${msg}`);
        }
      }

      if (imported > 0) {
        invalidateAll();
      }

      setImportSummary({ imported, errors });
      onNotify(
        errors.length > 0
          ? `Imported ${imported} products (${errors.length} skipped/failed).`
          : `Imported ${imported} products from CSV.`,
      );
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Could not read CSV file.");
    } finally {
      setImportingCsv(false);
    }
  };

  const activePct =
    stats && stats.total_products > 0
      ? Math.round((stats.active_products / stats.total_products) * 100)
      : 0;

  const adminInitials = (currentUser?.name ?? "Admin")
    .split(" ")
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");

  const sectionMeta: Record<AdminTab, { title: string; subtitle: string }> = {
    products: {
      title: "Manage Products",
      subtitle: "Catalog inventory, pricing, stock counts, and tax rules.",
    },
    orders: {
      title: "Orders",
      subtitle: "Customer order queue, fulfillment workflow, and item adjustments.",
    },
    tax: {
      title: "Tax Settings",
      subtitle: "Global VAT settings, product tax overrides, and rate presets.",
    },
    media: {
      title: "Media Library",
      subtitle: "Product images stored in MySQL and ready to reuse.",
    },
  };

  const selectTab = (next: AdminTab) => {
    setTab(next);
    setSidebarOpen(false);
  };

  return (
    <div className="flex min-h-screen flex-1 bg-[#F4F7FA] text-[#0B2239]">
      {/* Mobile Sidebar Backdrop */}
      {sidebarOpen && (
        <div
          className="fixed inset-0 z-40 bg-[#0B2239]/45 backdrop-blur-xs lg:hidden"
          role="presentation"
          onClick={() => setSidebarOpen(false)}
        />
      )}

      {/* Left Deep-Blue Portal Sidebar (matching UrbanMarket storefront palette) */}
      <aside
        aria-label="Admin sidebar navigation"
        className={`fixed inset-y-0 left-0 z-50 flex w-60 shrink-0 flex-col border-r border-[#064C7B] bg-[#1167AA] text-white transition-transform duration-200 lg:static lg:translate-x-0 ${
          sidebarOpen ? "translate-x-0" : "-translate-x-full"
        }`}
      >
        <div className="flex h-14 items-center justify-between border-b border-white/10 px-4">
          <div className="flex items-center gap-2">
            <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-[#FFC629] text-xs font-extrabold text-[#0B2239]">
              UM
            </span>
            <span className="text-sm font-extrabold tracking-tight text-white">
              Urban<span className="text-[#FFC629]">Portal</span>
            </span>
          </div>
          <button
            type="button"
            onClick={() => setSidebarOpen(false)}
            aria-label="Close admin sidebar"
            className="rounded-lg p-1 text-white/75 hover:bg-white/10 hover:text-white lg:hidden"
          >
            <CloseIcon className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-3 py-4" role="tablist" aria-label="Admin sections">
          <p className="px-2.5 text-[10px] font-bold uppercase tracking-wider text-white/55">
            Store Management
          </p>
          <div className="mt-2 space-y-1">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "products"}
              onClick={() => selectTab("products")}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-xs font-semibold transition ${
                tab === "products"
                  ? "bg-white/15 text-white ring-1 ring-white/15"
                  : "text-white/80 hover:bg-white/10 hover:text-white"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <span className={`h-2 w-2 rounded-full ${tab === "products" ? "bg-[#FFC629]" : "bg-white/40"}`} />
                Manage Products
              </span>
              <span className="rounded bg-white/10 px-1.5 py-0.5 text-[10px] font-bold text-white/90">
                {stats?.total_products ?? adminProducts.length}
              </span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={tab === "orders"}
              onClick={() => selectTab("orders")}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-xs font-semibold transition ${
                tab === "orders"
                  ? "bg-white/15 text-white ring-1 ring-white/15"
                  : "text-white/80 hover:bg-white/10 hover:text-white"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <span className={`h-2 w-2 rounded-full ${tab === "orders" ? "bg-[#FFC629]" : "bg-white/40"}`} />
                Orders
              </span>
              {pendingOrdersCount > 0 && (
                <span className="rounded-full bg-[#FFC629] px-2 py-0.5 text-[10px] font-extrabold text-[#0B2239]">
                  {pendingOrdersCount}
                </span>
              )}
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={tab === "media"}
              onClick={() => selectTab("media")}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-xs font-semibold transition ${
                tab === "media"
                  ? "bg-white/15 text-white ring-1 ring-white/15"
                  : "text-white/80 hover:bg-white/10 hover:text-white"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <span className={`h-2 w-2 rounded-full ${tab === "media" ? "bg-[#FFC629]" : "bg-white/40"}`} />
                Media Library
              </span>
            </button>
          </div>

          <p className="mt-6 px-2.5 text-[10px] font-bold uppercase tracking-wider text-white/55">
            Merchandising &amp; System
          </p>
          <div className="mt-2 space-y-1">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "tax"}
              onClick={() => selectTab("tax")}
              className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs font-semibold transition ${
                tab === "tax"
                  ? "bg-white/15 text-white ring-1 ring-white/15"
                  : "text-white/80 hover:bg-white/10 hover:text-white"
              }`}
            >
              <span className={`h-2 w-2 rounded-full ${tab === "tax" ? "bg-[#FFC629]" : "bg-white/40"}`} />
              Tax Settings
            </button>
          </div>
        </div>

        <div className="space-y-2 border-t border-white/10 p-3">
          <button
            type="button"
            onClick={onBackToStore}
            className="flex w-full items-center justify-center rounded-lg border border-white/20 bg-white/10 px-3 py-2 text-xs font-semibold text-white transition hover:bg-white/20"
          >
            Back to Storefront
          </button>
          <button
            type="button"
            onClick={() => {
              onBackToStore();
              signOut();
            }}
            className="flex w-full items-center justify-center rounded-lg px-3 py-1.5 text-xs font-medium text-white/75 transition hover:bg-white/10 hover:text-white"
          >
            Sign out
          </button>
        </div>
      </aside>

      {/* Main Content Area */}
      <main className="min-w-0 flex-1">
        {/* Top Portal Utility Bar */}
        <div className="flex h-14 items-center justify-between gap-3 border-b border-[#E2EAF1] bg-white px-4 sm:px-6">
          <div className="flex min-w-0 items-center gap-3">
            <button
              type="button"
              onClick={() => setSidebarOpen(true)}
              aria-label="Open admin menu"
              className="flex h-8 w-8 items-center justify-center rounded-lg border border-[#E2EAF1] text-[#0B2239] hover:bg-[#F4F7FA] lg:hidden"
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" className="h-4 w-4" aria-hidden="true">
                <path d="M4 6h16M4 12h16M4 18h16" />
              </svg>
            </button>
            <div className="min-w-0">
              <p className="truncate text-sm font-bold text-[#0B2239]">
                {sectionMeta[tab].title}
              </p>
              <p className="hidden truncate text-[11px] text-[#607487] sm:block">
                Store Management Dashboard
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <label className="cursor-pointer rounded-lg border border-[#E2EAF1] bg-white px-3 py-1.5 text-xs font-semibold text-[#0B2239] transition hover:border-[#1167AA]">
              <span>{importingCsv ? "Importing..." : "Import CSV"}</span>
              <input
                type="file"
                accept=".csv,text/csv"
                aria-label="Import products CSV"
                disabled={importingCsv}
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file) void handleImportCsv(file);
                  e.target.value = "";
                }}
                className="sr-only"
              />
            </label>
            <button
              type="button"
              disabled={exportingCsv}
              onClick={() => void handleExportCsv()}
              className="rounded-lg border border-[#E2EAF1] bg-white px-3 py-1.5 text-xs font-semibold text-[#0B2239] transition hover:border-[#1167AA] disabled:opacity-50"
            >
              {exportingCsv ? "Exporting..." : "Export CSV"}
            </button>
            <div className="hidden items-center gap-2 rounded-lg border border-[#E2EAF1] bg-[#F4F7FA] py-1 pl-1.5 pr-2.5 sm:flex">
              <span className="flex h-6 w-6 items-center justify-center rounded-full bg-[#FFC629] text-[10px] font-bold text-[#0B2239]">
                {adminInitials}
              </span>
              <span className="max-w-[110px] truncate text-xs font-semibold text-[#0B2239]">
                {currentUser?.name}
              </span>
            </div>
          </div>
        </div>

        <div className="mx-auto max-w-6xl space-y-5 p-4 sm:p-6">
          {/* Page Title + List/Board Switcher + Primary CTA */}
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h1 className="text-xl font-extrabold tracking-tight text-[#0B2239] sm:text-2xl">
                {sectionMeta[tab].title}
              </h1>
              <p className="text-xs text-[#607487]">{sectionMeta[tab].subtitle}</p>
            </div>

            <div className="flex items-center gap-2">
              {tab === "products" && (
                <div
                  role="group"
                  aria-label="Product view layout"
                  className="inline-flex rounded-lg border border-[#E2EAF1] bg-white p-0.5 text-xs font-semibold"
                >
                  <button
                    type="button"
                    aria-pressed={viewMode === "list"}
                    onClick={() => setViewMode("list")}
                    className={`rounded-md px-3 py-1.5 transition ${
                      viewMode === "list"
                        ? "bg-[#1167AA] text-white"
                        : "text-[#607487] hover:text-[#0B2239]"
                    }`}
                  >
                    List
                  </button>
                  <button
                    type="button"
                    aria-pressed={viewMode === "board"}
                    onClick={() => setViewMode("board")}
                    className={`rounded-md px-3 py-1.5 transition ${
                      viewMode === "board"
                        ? "bg-[#1167AA] text-white"
                        : "text-[#607487] hover:text-[#0B2239]"
                    }`}
                  >
                    Board
                  </button>
                </div>
              )}

              <button
                type="button"
                onClick={() => openCreateForm()}
                className="rounded-lg bg-[#1167AA] px-4 py-2 text-xs font-bold text-white shadow-xs transition hover:bg-[#064C7B]"
              >
                + New Product
              </button>
            </div>
          </div>

          {importSummary && (
            <div
              role="status"
              className={`flex items-start justify-between gap-4 rounded-xl border px-4 py-3 text-xs ${
                importSummary.errors.length > 0
                  ? "border-amber-200 bg-amber-50 text-amber-950"
                  : "border-emerald-200 bg-emerald-50 text-emerald-950"
              }`}
            >
              <div>
                <p className="font-bold">
                  CSV Import Complete: {importSummary.imported} created
                  {importSummary.errors.length > 0
                    ? `, ${importSummary.errors.length} skipped/failed`
                    : ""}
                </p>
                {importSummary.errors.length > 0 && (
                  <ul className="mt-1.5 list-disc space-y-0.5 pl-4">
                    {importSummary.errors.slice(0, 6).map((err, idx) => (
                      <li key={idx}>{err}</li>
                    ))}
                    {importSummary.errors.length > 6 && (
                      <li>And {importSummary.errors.length - 6} more...</li>
                    )}
                  </ul>
                )}
              </div>
              <button
                type="button"
                onClick={() => setImportSummary(null)}
                aria-label="Dismiss import summary"
                className="rounded-full p-1 hover:bg-black/5"
              >
                <CloseIcon className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {/* Dashboard 5-Card KPI Strip (with micro icons & Active Listings progress bar) */}
          <section aria-label="Dashboard statistics">
            {dashboardQuery.isError && (
              <div role="alert" className="mb-4 rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-xs font-medium text-red-800">
                {dashboardQuery.error instanceof Error
                  ? dashboardQuery.error.message
                  : "Could not load dashboard metrics."}
              </div>
            )}
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
              <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                <div className="flex items-center justify-between">
                  <p className="text-xs font-semibold text-[#607487]">Total Products</p>
                  <span className="text-xs font-bold text-[#1167AA]">Catalog</span>
                </div>
                <p className="mt-2 text-2xl font-extrabold text-[#0B2239]">
                  {dashboardQuery.isPending ? "..." : (stats?.total_products ?? 0)}
                </p>
                <p className="mt-1 text-[11px] text-[#607487]">All catalog entries</p>
              </div>

              <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                <div className="flex items-center justify-between">
                  <p className="text-xs font-semibold text-[#607487]">Active Listings</p>
                  <CheckIcon className="h-3.5 w-3.5 text-[#0F8A4F]" />
                </div>
                <div className="mt-2 flex items-baseline gap-1.5">
                  <span className="text-2xl font-extrabold text-[#0F8A4F]">
                    {dashboardQuery.isPending ? "..." : (stats?.active_products ?? 0)}
                  </span>
                  <span className="text-xs font-semibold text-[#607487]">({activePct}%)</span>
                </div>
                <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#E2EAF1]">
                  <div
                    className="h-full rounded-full bg-[#0F8A4F] transition-all"
                    style={{ width: `${activePct}%` }}
                  />
                </div>
              </div>

              <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                <div className="flex items-center justify-between">
                  <p className="text-xs font-semibold text-[#607487]">Pending Orders</p>
                  <span className="h-2 w-2 rounded-full bg-[#FFC629]" />
                </div>
                <p className="mt-2 text-2xl font-extrabold text-[#1167AA]">
                  {pendingOrdersCount}
                </p>
                <p className="mt-1 text-[11px] text-[#607487]">Awaiting confirmation</p>
              </div>

              <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                <div className="flex items-center justify-between">
                  <p className="text-xs font-semibold text-[#607487]">Low Stock Alerts</p>
                  <span className="h-2 w-2 rounded-full bg-[#B42318]" />
                </div>
                <p className="mt-2 text-2xl font-extrabold text-[#B42318]">
                  {dashboardQuery.isPending ? "..." : (stats?.low_stock_products ?? 0)}
                </p>
                <p className="mt-1 text-[11px] text-[#607487]">Products needing restock</p>
              </div>

              {stats?.total_users === null ? (
                <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                  <div className="flex items-center justify-between">
                    <p className="text-xs font-semibold text-[#607487]">Media Assets</p>
                    <span className="text-[11px] font-bold text-[#1167AA]">Files</span>
                  </div>
                  <p className="mt-2 text-2xl font-extrabold text-[#0B2239]">
                    {dashboardQuery.isPending ? "..." : (stats?.media_count ?? 0)}
                  </p>
                  <p className="mt-1 text-[11px] text-[#607487]">Stored product images</p>
                </div>
              ) : (
                <div className="rounded-xl border border-[#E2EAF1] bg-white p-4">
                  <div className="flex items-center justify-between">
                    <p className="text-xs font-semibold text-[#607487]">Total Users</p>
                    <span className="text-[11px] font-bold text-[#1167AA]">Users</span>
                  </div>
                  <p className="mt-2 text-2xl font-extrabold text-[#0B2239]">
                    {dashboardQuery.isPending ? "..." : (stats?.total_users ?? 0)}
                  </p>
                  <p className="mt-1 text-[11px] text-[#607487]">Registered accounts</p>
                </div>
              )}
            </div>
          </section>

      {tab === "products" ? (
        <section aria-label="Manage products" className="space-y-4">
          {/* Clean Horizontal Search & Filter Toolbar */}
          <div className="flex flex-wrap items-center gap-2 rounded-xl border border-[#E2EAF1] bg-white p-2.5">
            <div className="relative min-w-[220px] flex-1">
              <SearchIcon className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-[#607487]" />
              <input
                type="search"
                aria-label="Search admin products"
                value={search}
                onChange={(e) => {
                  setSearch(e.target.value);
                  setPage(1);
                }}
                placeholder="Search products, SKU, category..."
                className="w-full rounded-lg border border-[#E2EAF1] bg-[#F4F7FA] py-2 pl-9 pr-3 text-xs text-[#0B2239] placeholder:text-[#607487] focus:border-[#1167AA] focus:bg-white focus:outline-none"
              />
            </div>

            <select
              aria-label="Filter admin category"
              value={categoryFilter}
              onChange={(e) => {
                setCategoryFilter(e.target.value);
                setPage(1);
              }}
              className="rounded-lg border border-[#E2EAF1] bg-white px-3 py-2 text-xs font-medium text-[#0B2239] focus:border-[#1167AA] focus:outline-none"
            >
              <option value="">All categories</option>
              {existingCategories.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </select>

            <select
              aria-label="Filter active status"
              value={activeFilter}
              onChange={(e) => {
                setActiveFilter(e.target.value as ActiveFilter);
                setPage(1);
              }}
              className="rounded-lg border border-[#E2EAF1] bg-white px-3 py-2 text-xs font-medium text-[#0B2239] focus:border-[#1167AA] focus:outline-none"
            >
              <option value="all">All statuses</option>
              <option value="active">Active only</option>
              <option value="inactive">Inactive only</option>
            </select>

            <select
              aria-label="Sort admin products"
              value={sort}
              onChange={(e) => {
                setSort(e.target.value as AdminSort);
                setPage(1);
              }}
              className="rounded-lg border border-[#E2EAF1] bg-white px-3 py-2 text-xs font-medium text-[#0B2239] focus:border-[#1167AA] focus:outline-none"
            >
              <option value="newest">Newest first</option>
              <option value="oldest">Oldest first</option>
              <option value="price_asc">Price: Low to High</option>
              <option value="price_desc">Price: High to Low</option>
              <option value="name_asc">Name: A to Z</option>
              <option value="name_desc">Name: Z to A</option>
            </select>

            <label className="flex items-center gap-1.5 rounded-lg border border-[#E2EAF1] bg-white px-3 py-2 text-xs font-semibold text-[#0B2239]">
              <input
                type="checkbox"
                checked={inStockOnly}
                onChange={(e) => {
                  setInStockOnly(e.target.checked);
                  setPage(1);
                }}
              />
              In stock
            </label>
          </div>

          {productsQuery.isError && (
            <div role="alert" className="rounded-xl border border-red-200 bg-red-50 p-4 text-sm text-red-800">
              {productsQuery.error instanceof Error
                ? productsQuery.error.message
                : "Failed to load admin products."}
            </div>
          )}

          {/* Product Rows (List Mode) / Cards (Board Mode) */}
          <div className="overflow-hidden rounded-xl border border-[#E2EAF1] bg-white">
            {productsQuery.isPending ? (
              <div className="px-4 py-10 text-center text-sm text-[#607487]">
                Loading products...
              </div>
            ) : adminProducts.length === 0 ? (
              <div className="px-4 py-10 text-center">
                <p className="font-semibold text-[#0B2239]">No products found</p>
                <p className="mt-1 text-xs text-[#607487]">
                  Create your first product or adjust your search filters.
                </p>
              </div>
            ) : viewMode === "list" ? (
              <ul className="divide-y divide-[#E2EAF1]">
                {adminProducts.map((p) => {
                  const lowStock = (p.stock ?? 0) <= 5;
                  const confirmingDelete = confirmDeleteId === p.id;
                  const tint = getEntityHighlight(p.category);
                  const activeItem = p.isActive !== false;
                  return (
                    <li
                      key={p.id}
                      className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 transition hover:bg-[#F4F7FA]/75"
                    >
                      {/* Left: Status dot + Thumbnail + Title/Meta */}
                      <div className="flex min-w-[240px] flex-1 items-center gap-3">
                        <span
                          aria-hidden="true"
                          className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-full ${
                            activeItem && (p.stock ?? 0) > 0
                              ? "bg-[#0F8A4F] text-white"
                              : "border border-[#CBD5E1] bg-white"
                          }`}
                        >
                          {activeItem && (p.stock ?? 0) > 0 && (
                            <CheckIcon className="h-3 w-3" />
                          )}
                        </span>

                        <img
                          src={p.image}
                          alt={p.name}
                          onError={(e) => {
                            if (p.fallbackImage && e.currentTarget.src !== p.fallbackImage) {
                              e.currentTarget.src = p.fallbackImage;
                            }
                          }}
                          className="h-10 w-10 shrink-0 rounded-lg border border-[#E2EAF1] bg-[#F4F7FA] object-cover"
                        />

                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <p className="truncate text-sm font-bold text-[#0B2239]">{p.name}</p>
                            <span className={`rounded px-2 py-0.5 text-[10px] font-bold ${tint.pill}`}>
                              {p.category}
                            </span>
                            {p.brand && (
                              <span className="rounded bg-[#F4F7FA] px-1.5 py-0.5 text-[10px] font-semibold text-[#1167AA]">
                                {p.brand}
                              </span>
                            )}
                            {p.sku && (
                              <span className="rounded bg-[#F4F7FA] px-1.5 py-0.5 text-[10px] font-semibold text-[#607487]">
                                {p.sku}
                              </span>
                            )}
                            {p.specs && p.specs.length > 0 && (
                              <span className="rounded bg-[#EEF5FC] px-1.5 py-0.5 text-[10px] font-semibold text-[#1167AA]">
                                {p.specs.length} specs
                              </span>
                            )}
                            {p.taxEnabled && p.taxPercentage !== undefined && (
                              <span className="rounded bg-[#EEF5FC] px-1.5 py-0.5 text-[10px] font-semibold text-[#1167AA]">
                                {p.taxType ?? "VAT"} {p.taxPercentage}%
                              </span>
                            )}
                          </div>
                          {p.description && (
                            <p className="mt-0.5 line-clamp-1 text-xs text-[#607487]">
                              {p.description}
                            </p>
                          )}
                        </div>
                      </div>

                      {/* Right: Price + Stock Badge + Active Badge + Row Actions */}
                      <div className="flex flex-wrap items-center gap-2.5">
                        <span className="min-w-[85px] text-right text-sm font-extrabold text-[#1167AA]">
                          {formatPrice(p.price)}
                        </span>

                        <span
                          className={`rounded-md px-2.5 py-1 text-[11px] font-semibold ${
                            (p.stock ?? 0) === 0
                              ? "bg-red-100 text-red-800"
                              : lowStock
                                ? "bg-amber-100 text-amber-800"
                                : "bg-[#EAF5EF] text-[#0F8A4F]"
                          }`}
                        >
                          {p.stock ?? 0} units
                        </span>

                        <button
                          type="button"
                          disabled={toggleActiveMutation.isPending}
                          onClick={() =>
                            toggleActiveMutation.mutate({
                              id: p.id,
                              nextActive: !activeItem,
                            })
                          }
                          className={`rounded-md px-2.5 py-1 text-[11px] font-semibold transition ${
                            activeItem
                              ? "bg-[#EEF5FC] text-[#1167AA] hover:bg-[#dceafb]"
                              : "bg-slate-200 text-slate-700 hover:bg-slate-300"
                          }`}
                        >
                          {activeItem ? "Active" : "Inactive"}
                        </button>

                        <button
                          type="button"
                          onClick={() => openEditForm(p)}
                          className="rounded-md border border-[#E2EAF1] px-2.5 py-1 text-[11px] font-semibold text-[#0B2239] hover:border-[#1167AA]"
                        >
                          Edit
                        </button>

                        {confirmingDelete ? (
                          <div className="inline-flex items-center gap-1">
                            <button
                              type="button"
                              disabled={deleteProductMutation.isPending}
                              onClick={() => deleteProductMutation.mutate(p.id)}
                              className="rounded-md bg-red-600 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-red-700"
                            >
                              Confirm
                            </button>
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteId(null)}
                              className="rounded-md border border-[#E2EAF1] px-2 py-1 text-[11px] font-semibold text-[#607487]"
                            >
                              Cancel
                            </button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            onClick={() => setConfirmDeleteId(p.id)}
                            className="rounded-md border border-red-200 px-2.5 py-1 text-[11px] font-semibold text-red-700 hover:bg-red-50"
                          >
                            Delete
                          </button>
                        )}
                      </div>
                    </li>
                  );
                })}
              </ul>
            ) : (
              <div className="grid gap-4 p-4 sm:grid-cols-2 lg:grid-cols-3">
                {adminProducts.map((p) => {
                  const confirmingDelete = confirmDeleteId === p.id;
                  const tint = getEntityHighlight(p.category);
                  const activeItem = p.isActive !== false;
                  return (
                    <div
                      key={p.id}
                      className="flex flex-col rounded-xl border border-[#E2EAF1] bg-white p-4 transition hover:border-[#1167AA]/40 hover:shadow-xs"
                    >
                      <div className="flex items-start gap-3">
                        <img
                          src={p.image}
                          alt={p.name}
                          onError={(e) => {
                            if (p.fallbackImage && e.currentTarget.src !== p.fallbackImage) {
                              e.currentTarget.src = p.fallbackImage;
                            }
                          }}
                          className="h-14 w-14 shrink-0 rounded-lg border border-[#E2EAF1] bg-[#F4F7FA] object-cover"
                        />
                        <div className="min-w-0 flex-1">
                          <span className={`inline-block rounded px-2 py-0.5 text-[10px] font-bold ${tint.pill}`}>
                            {p.category}
                          </span>
                          <p className="mt-1 truncate text-sm font-bold text-[#0B2239]">{p.name}</p>
                          <p className="text-xs font-extrabold text-[#1167AA]">{formatPrice(p.price)}</p>
                        </div>
                      </div>
                      <div className="mt-3 flex items-center justify-between border-t border-[#F1F5F9] pt-3 text-[11px]">
                        <span className="font-semibold text-[#607487]">
                          Stock: {p.stock ?? 0} | {activeItem ? "Active" : "Inactive"}
                        </span>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => openEditForm(p)}
                            className="rounded border border-[#E2EAF1] px-2.5 py-1 font-semibold text-[#0B2239] hover:border-[#1167AA]"
                          >
                            Edit
                          </button>
                          {confirmingDelete ? (
                            <button
                              type="button"
                              onClick={() => deleteProductMutation.mutate(p.id)}
                              className="rounded bg-red-600 px-2.5 py-1 font-semibold text-white"
                            >
                              Confirm
                            </button>
                          ) : (
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteId(p.id)}
                              className="rounded border border-red-200 px-2.5 py-1 font-semibold text-red-700"
                            >
                              Delete
                            </button>
                          )}
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {pagination && pagination.total_pages > 1 && (
              <div className="flex items-center justify-between border-t border-[#E2EAF1] px-4 py-3 text-xs text-[#607487]">
                <span>
                  Page {pagination.page} of {pagination.total_pages} ({pagination.total} total)
                </span>
                <div className="flex gap-2">
                  <button
                    type="button"
                    disabled={page <= 1}
                    onClick={() => setPage((p) => Math.max(1, p - 1))}
                    className="rounded-lg border border-[#E2EAF1] px-3 py-1 font-semibold text-[#0B2239] disabled:opacity-40"
                  >
                    Previous
                  </button>
                  <button
                    type="button"
                    disabled={page >= pagination.total_pages}
                    onClick={() => setPage((p) => p + 1)}
                    className="rounded-lg border border-[#E2EAF1] px-3 py-1 font-semibold text-[#0B2239] disabled:opacity-40"
                  >
                    Next
                  </button>
                </div>
              </div>
            )}
          </div>
        </section>
      ) : tab === "orders" ? (
        <AdminOrdersTab onNotify={onNotify} />
      ) : tab === "tax" ? (
        <AdminTaxTab onNotify={onNotify} />
      ) : (
        <section aria-label="Media library" className="space-y-4">
          <div className="flex flex-col justify-between gap-4 rounded-2xl border border-[#e3e9f0] bg-white p-5 sm:flex-row sm:items-center">
            <div>
              <h2 className="text-base font-bold text-[#12233a]">Upload Product Images</h2>
              <p className="text-xs text-[#5b6b80]">
                Images are stored in MySQL (`POST /admin/uploads`) and served at `/uploads/&lt;id&gt;`. Max 5 MB (JPEG, PNG, GIF, WebP).
              </p>
            </div>
            <label className="inline-flex cursor-pointer items-center gap-2 rounded-full bg-[#0072bc] px-5 py-2.5 text-xs font-semibold text-white transition hover:bg-[#0b4f99]">
              <span>{uploadImageMutation.isPending ? "Uploading..." : "Upload Image"}</span>
              <input
                type="file"
                accept="image/jpeg,image/png,image/gif,image/webp"
                disabled={uploadImageMutation.isPending}
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file) uploadImageMutation.mutate(file);
                  e.target.value = "";
                }}
                className="sr-only"
              />
            </label>
          </div>

          {mediaError && (
            <p role="alert" className="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-xs font-medium text-red-800">
              {mediaError}
            </p>
          )}

          {imagesQuery.isPending ? (
            <p className="rounded-2xl border border-[#e3e9f0] bg-white p-8 text-center text-sm text-[#5b6b80]">
              Loading uploaded images...
            </p>
          ) : (imagesQuery.data ?? []).length === 0 ? (
            <div className="rounded-2xl border border-dashed border-[#c9d8e8] bg-white p-10 text-center">
              <p className="font-bold text-[#12233a]">No uploaded images yet</p>
              <p className="mt-1 text-xs text-[#5b6b80]">
                Upload an image above to reuse across your products.
              </p>
            </div>
          ) : (
            <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
              {(imagesQuery.data ?? []).map((img) => (
                <li
                  key={img.id}
                  className="flex flex-col overflow-hidden rounded-2xl border border-[#e3e9f0] bg-white"
                >
                  <img
                    src={img.image_url}
                    alt={img.filename}
                    className="aspect-[4/3] w-full bg-[#f4f7fb] object-cover"
                  />
                  <div className="flex flex-1 flex-col p-3.5">
                    <p className="truncate text-sm font-bold text-[#12233a]">{img.filename}</p>
                    <p className="text-xs text-[#66768c]">
                      {img.content_type} · {formatBytes(img.size_bytes)}
                    </p>
                    <div className="mt-auto flex flex-wrap gap-1.5 pt-3">
                      <button
                        type="button"
                        onClick={() => openCreateForm(img.image_url)}
                        className="rounded-full bg-[#0072bc] px-3 py-1 text-[11px] font-semibold text-white hover:bg-[#0b4f99]"
                      >
                        Use in Product
                      </button>
                      <button
                        type="button"
                        onClick={() => void copyImageUrl(img)}
                        className="rounded-full border border-[#c9d8e8] px-3 py-1 text-[11px] font-semibold text-[#12233a] hover:border-[#0072bc]"
                      >
                        Copy URL
                      </button>
                      <button
                        type="button"
                        disabled={deleteImageMutation.isPending}
                        onClick={() => deleteImageMutation.mutate(img.id)}
                        className="rounded-full border border-red-200 px-3 py-1 text-[11px] font-semibold text-red-700 hover:bg-red-50"
                      >
                        Delete
                      </button>
                    </div>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      {/* Create / Edit Product Modal */}
      {editorOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#12233a]/55 p-4 backdrop-blur-sm"
          role="presentation"
          onClick={(e) => {
            if (e.target === e.currentTarget && !saveProductMutation.isPending) {
              setEditorOpen(false);
            }
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="product-editor-title"
            className="flex max-h-[92vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-[#e3e9f0] bg-white shadow-2xl"
          >
            <div className="flex items-center justify-between border-b border-[#e3e9f0] px-6 py-4">
              <h2 id="product-editor-title" className="text-lg font-bold text-[#12233a]">
                {editingId !== null ? "Edit Product" : "Create New Product"}
              </h2>
              <button
                type="button"
                onClick={() => setEditorOpen(false)}
                aria-label="Close product editor"
                className="rounded-full p-2 text-[#5b6b80] hover:bg-[#f4f7fb] hover:text-[#12233a]"
              >
                <CloseIcon />
              </button>
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                setFormError(null);
                saveProductMutation.mutate();
              }}
              className="space-y-4 overflow-y-auto p-6"
            >
              <div>
                <label htmlFor="editor-name" className="block text-xs font-semibold text-[#33465f]">
                  Product Name
                </label>
                <input
                  id="editor-name"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Wireless Headphones"
                  className={inputClass}
                />
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <div>
                  <label htmlFor="editor-price" className="block text-xs font-semibold text-[#33465f]">
                    Price (Rs.)
                  </label>
                  <input
                    id="editor-price"
                    type="number"
                    step="0.01"
                    min="0.01"
                    required
                    value={price}
                    onChange={(e) => setPrice(e.target.value)}
                    placeholder="7999"
                    className={inputClass}
                  />
                </div>
                <div>
                  <label htmlFor="editor-stock" className="block text-xs font-semibold text-[#33465f]">
                    Stock Quantity
                  </label>
                  <input
                    id="editor-stock"
                    type="number"
                    min="0"
                    required
                    value={stock}
                    onChange={(e) => setStock(e.target.value)}
                    className={inputClass}
                  />
                </div>
              </div>

              <div className="grid gap-3 sm:grid-cols-3">
                <div>
                  <label htmlFor="editor-category" className="block text-xs font-semibold text-[#33465f]">
                    Category
                  </label>
                  <input
                    id="editor-category"
                    required
                    value={category}
                    onChange={(e) => setCategory(e.target.value)}
                    placeholder="Electronics"
                    className={inputClass}
                  />
                </div>
                <div>
                  <label htmlFor="editor-brand" className="block text-xs font-semibold text-[#33465f]">
                    Brand (optional)
                  </label>
                  <input
                    id="editor-brand"
                    value={brand}
                    onChange={(e) => setBrand(e.target.value)}
                    placeholder="CG / Sony / Samsung"
                    className={inputClass}
                  />
                </div>
                <div>
                  <label htmlFor="editor-sku" className="block text-xs font-semibold text-[#33465f]">
                    SKU / Model (optional)
                  </label>
                  <input
                    id="editor-sku"
                    value={sku}
                    onChange={(e) => setSku(e.target.value)}
                    placeholder="ELEC-001"
                    className={inputClass}
                  />
                </div>
              </div>

              <div>
                <div className="flex items-center justify-between gap-2">
                  <label htmlFor="editor-desc" className="block text-xs font-semibold text-[#33465f]">
                    Overview / Description
                  </label>
                  <span
                    className={`text-[11px] font-medium ${
                      serializedDescription.length > 4800 ? "text-rose-600" : "text-[#607487]"
                    }`}
                  >
                    {serializedDescription.length} / 5,000 chars total
                  </span>
                </div>
                <textarea
                  id="editor-desc"
                  rows={2}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Short product summary shown in cards and overview..."
                  className={inputClass}
                />
              </div>

              {/* About This Product Highlights */}
              <div className="rounded-xl border border-[#e3e9f0] bg-[#f8fafd] p-4 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <p className="text-xs font-bold text-[#12233a]">About This Product (Highlights)</p>
                    <p className="text-[11px] text-[#5b6b80]">
                      Key features shown as a checkmark list on the product page.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => setHighlights((prev) => [...prev, ""])}
                    className="rounded-full border border-[#c9d8e8] bg-white px-3 py-1 text-[11px] font-semibold text-[#1167AA] hover:border-[#1167AA]"
                  >
                    + Add Highlight
                  </button>
                </div>
                <div className="space-y-2">
                  {highlights.map((item, idx) => (
                    <div key={idx} className="flex items-center gap-2">
                      <input
                        aria-label={`Highlight ${idx + 1}`}
                        value={item}
                        onChange={(e) => {
                          const nextVal = e.target.value;
                          setHighlights((prev) =>
                            prev.map((h, i) => (i === idx ? nextVal : h)),
                          );
                        }}
                        placeholder="e.g. 9 Cooking Preset Menu, Auto Shut-Off..."
                        className="min-w-0 flex-1 rounded-lg border border-[#c9d8e8] bg-white px-3 py-1.5 text-xs text-[#12233a] placeholder:text-[#8b99ab] focus:border-[#0072bc] focus:outline-none"
                      />
                      {highlights.length > 1 && (
                        <button
                          type="button"
                          onClick={() =>
                            setHighlights((prev) => prev.filter((_, i) => i !== idx))
                          }
                          aria-label={`Remove highlight ${idx + 1}`}
                          className="rounded-lg border border-[#e3e9f0] bg-white px-2.5 py-1.5 text-[11px] font-semibold text-[#607487] hover:text-rose-700"
                        >
                          Remove
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              </div>

              {/* Technical Specifications (At a glance + Spec Table) */}
              <div className="rounded-xl border border-[#e3e9f0] bg-[#f8fafd] p-4 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <p className="text-xs font-bold text-[#12233a]">
                      Technical Specifications
                    </p>
                    <p className="text-[11px] text-[#5b6b80]">
                      First 6 rows also appear under &ldquo;At a glance&rdquo; below the product photo.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      setSpecRows((prev) => [...prev, { label: "", value: "" }])
                    }
                    className="rounded-full border border-[#c9d8e8] bg-white px-3 py-1 text-[11px] font-semibold text-[#1167AA] hover:border-[#1167AA]"
                  >
                    + Add Specification
                  </button>
                </div>
                <div className="space-y-2">
                  {specRows.map((row, idx) => (
                    <div key={idx} className="grid grid-cols-[1fr_1fr_auto] gap-2">
                      <input
                        aria-label={`Specification ${idx + 1} label`}
                        value={row.label}
                        onChange={(e) => {
                          const nextLabel = e.target.value;
                          setSpecRows((prev) =>
                            prev.map((r, i) => (i === idx ? { ...r, label: nextLabel } : r)),
                          );
                        }}
                        placeholder="Spec name (e.g. Capacity)"
                        className="min-w-0 rounded-lg border border-[#c9d8e8] bg-white px-3 py-1.5 text-xs text-[#12233a] placeholder:text-[#8b99ab] focus:border-[#0072bc] focus:outline-none"
                      />
                      <input
                        aria-label={`Specification ${idx + 1} value`}
                        value={row.value}
                        onChange={(e) => {
                          const nextValue = e.target.value;
                          setSpecRows((prev) =>
                            prev.map((r, i) => (i === idx ? { ...r, value: nextValue } : r)),
                          );
                        }}
                        placeholder="Value (e.g. 7.2 Liter)"
                        className="min-w-0 rounded-lg border border-[#c9d8e8] bg-white px-3 py-1.5 text-xs text-[#12233a] placeholder:text-[#8b99ab] focus:border-[#0072bc] focus:outline-none"
                      />
                      {specRows.length > 1 && (
                        <button
                          type="button"
                          onClick={() =>
                            setSpecRows((prev) => prev.filter((_, i) => i !== idx))
                          }
                          aria-label={`Remove specification ${idx + 1}`}
                          className="rounded-lg border border-[#e3e9f0] bg-white px-2.5 py-1.5 text-[11px] font-semibold text-[#607487] hover:text-rose-700"
                        >
                          Remove
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              </div>

              {/* Warranty & Delivery Notes */}
              <div className="grid gap-3 sm:grid-cols-2">
                <div>
                  <label htmlFor="editor-warranty" className="block text-xs font-semibold text-[#33465f]">
                    Warranty Coverage (optional)
                  </label>
                  <input
                    id="editor-warranty"
                    value={warranty}
                    onChange={(e) => setWarranty(e.target.value)}
                    placeholder="e.g. 1 Year Brand Warranty"
                    className={inputClass}
                  />
                </div>
                <div>
                  <label htmlFor="editor-delivery" className="block text-xs font-semibold text-[#33465f]">
                    Delivery Note (optional)
                  </label>
                  <input
                    id="editor-delivery"
                    value={deliveryInfo}
                    onChange={(e) => setDeliveryInfo(e.target.value)}
                    placeholder="e.g. Free delivery inside Kathmandu Valley"
                    className={inputClass}
                  />
                </div>
              </div>

              <div className="rounded-xl border border-[#e3e9f0] bg-[#f4f7fb] p-4 space-y-3">
                <p className="text-xs font-bold text-[#12233a]">Product Image</p>
                {effectivePreview && (
                  <img
                    src={effectivePreview}
                    alt="Product preview"
                    className="h-36 w-full rounded-lg border border-[#e3e9f0] bg-white object-contain"
                  />
                )}
                <div>
                  <label htmlFor="editor-image-file" className="block text-xs font-semibold text-[#33465f]">
                    Upload Image File (JPEG/PNG/GIF/WebP, max 5 MB)
                  </label>
                  <input
                    id="editor-image-file"
                    type="file"
                    accept="image/jpeg,image/png,image/gif,image/webp"
                    onChange={(e) => setImageFile(e.target.files?.[0] ?? null)}
                    className="mt-1 block w-full text-xs text-[#33465f]"
                  />
                </div>
                <div>
                  <label htmlFor="editor-image-url" className="block text-xs font-semibold text-[#33465f]">
                    Or Image URL (http://, https://, or /uploads/...)
                  </label>
                  <input
                    id="editor-image-url"
                    type="text"
                    value={imageUrl}
                    onChange={(e) => setImageUrl(e.target.value)}
                    placeholder="https://example.com/product.jpg"
                    className={inputClass}
                  />
                </div>
                {(imagesQuery.data ?? []).length > 0 && (
                  <div>
                    <p className="text-[11px] font-semibold text-[#5b6b80]">
                      Quick-pick from Media Library:
                    </p>
                    <div className="mt-1.5 flex gap-2 overflow-x-auto pb-1">
                      {(imagesQuery.data ?? []).map((img) => {
                        const selected = imageUrl === img.image_url && !imageFile;
                        return (
                          <button
                            key={img.id}
                            type="button"
                            onClick={() => {
                              setImageFile(null);
                              setImageUrl(img.image_url);
                            }}
                            className={`relative shrink-0 overflow-hidden rounded-lg border-2 ${
                              selected ? "border-[#0072bc]" : "border-transparent"
                            }`}
                          >
                            <img
                              src={img.image_url}
                              alt={img.filename}
                              className="h-12 w-12 object-cover"
                            />
                            {selected && (
                              <span className="absolute right-0.5 top-0.5 rounded-full bg-[#0072bc] p-0.5 text-white">
                                <CheckIcon className="h-2.5 w-2.5" />
                              </span>
                            )}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>

              <div className="rounded-xl border border-[#e3e9f0] bg-[#f8fafd] p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <p className="text-xs font-bold text-[#12233a]">Tax Configuration (optional)</p>
                  <label className="flex items-center gap-1.5 text-xs font-semibold text-[#33465f]">
                    <input
                      type="checkbox"
                      checked={prodTaxEnabled}
                      onChange={(e) => setProdTaxEnabled(e.target.checked)}
                    />
                    Tax enabled
                  </label>
                </div>
                {prodTaxEnabled && (
                  <div className="grid gap-3 sm:grid-cols-2">
                    <div>
                      <label htmlFor="editor-tax-type" className="block text-xs font-semibold text-[#33465f]">
                        Tax Type
                      </label>
                      <input
                        id="editor-tax-type"
                        value={prodTaxType}
                        onChange={(e) => setProdTaxType(e.target.value)}
                        placeholder="VAT"
                        className={inputClass}
                      />
                    </div>
                    <div>
                      <label htmlFor="editor-tax-pct" className="block text-xs font-semibold text-[#33465f]">
                        Tax Rate (%)
                      </label>
                      <input
                        id="editor-tax-pct"
                        type="number"
                        step="0.01"
                        min="0"
                        max="100"
                        value={prodTaxPct}
                        onChange={(e) => setProdTaxPct(e.target.value)}
                        placeholder="13"
                        className={inputClass}
                      />
                    </div>
                    <label className="flex items-center gap-2 text-xs font-semibold text-[#33465f] sm:col-span-2">
                      <input
                        type="checkbox"
                        checked={prodPriceIncludesTax}
                        onChange={(e) => setProdPriceIncludesTax(e.target.checked)}
                      />
                      Tax already included in listed amount
                    </label>
                  </div>
                )}
              </div>

              <label className="flex items-center gap-2 text-xs font-semibold text-[#33465f]">
                <input
                  type="checkbox"
                  checked={isActive}
                  onChange={(e) => setIsActive(e.target.checked)}
                />
                Active (visible to customers in storefront)
              </label>

              {formError && (
                <p role="alert" className="rounded-xl border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-800">
                  {formError}
                </p>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setEditorOpen(false)}
                  className="rounded-full border border-[#c9d8e8] px-5 py-2 text-sm font-semibold text-[#12233a]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={saveProductMutation.isPending}
                  className="rounded-full bg-[#0072bc] px-6 py-2 text-sm font-semibold text-white hover:bg-[#0b4f99] disabled:opacity-60"
                >
                  {saveProductMutation.isPending
                    ? "Saving..."
                    : editingId !== null
                      ? "Save Changes"
                      : "Create Product"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
        </div>
      </main>
    </div>
  );
}
