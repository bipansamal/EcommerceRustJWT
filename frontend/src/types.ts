export interface Product {
  id: number | string;
  name: string;
  brand?: string;
  description: string;
  longDescription?: string;
  price: number;
  originalPrice?: number;
  stock?: number;
  sku?: string;
  isActive?: boolean;
  category: string;
  image: string;
  fallbackImage?: string;
  badge?: string;
  rating?: number;
  reviewCount?: number;
  colorway?: string;
  specs?: string[];
  highlights?: string[];
  warranty?: string;
  deliveryInfo?: string;
  createdAt?: string;
  taxEnabled?: boolean;
  taxRateId?: string | null;
  taxType?: string;
  taxPercentage?: number;
  priceIncludesTax?: boolean;
}

export interface TaxRate {
  id: string;
  name: string;
  rate: number;
  isDefault: boolean;
  isActive: boolean;
  createdAt?: string;
  updatedAt?: string;
}

export interface TaxSettings {
  taxEnabled: boolean;
  defaultTaxRateId: string | null;
  defaultTaxRate: number;
  priceIncludesTax: boolean;
  updatedAt?: string;
}

export interface CartItem extends Product {
  quantity: number;
  itemId?: number | string;
  productId?: number | string;
  subtotal?: number;
  taxEnabled?: boolean;
  taxName?: string;
  taxRate?: number;
  priceIncludesTax?: boolean;
  taxAmount?: number;
  lineTotal?: number;
}

export type OrderStatus =
  | "pending"
  | "confirmed"
  | "processing"
  | "shipped"
  | "delivered"
  | "cancelled";

export interface OrderStatusHistoryEntry {
  id?: string;
  status: OrderStatus;
  note?: string | null;
  changedBy?: string | null;
  createdAt: string;
}

export type PaymentMethod =
  | "Cash on Delivery"
  | "Cash on Delivery (COD)"
  | "COD"
  | "eSewa"
  | "Khalti";

export type DeliveryAddressLabel = "HOME" | "OFFICE";

export interface DeliveryLocation {
  label: string;
  lat: number;
  lng: number;
  distanceKm: number;
  addressId?: string;
  regionId?: string;
  cityId?: string;
  areaId?: string;
  deliveryFee?: number;
  fullName?: string;
  phone?: string;
  region?: string;
  city?: string;
  area?: string;
  building?: string;
  landmark?: string;
  addressLine?: string;
  deliveryLabel?: DeliveryAddressLabel;
}

export interface SavedAddress {
  id: string;
  tag: DeliveryAddressLabel;
  fullName: string;
  phone: string;
  regionId?: string;
  cityId?: string;
  areaId?: string;
  region: string;
  city: string;
  area: string;
  building: string;
  landmark: string;
  addressLine: string;
  deliveryFee?: number;
  location: DeliveryLocation;
}

export interface PromoCode {
  code: string;
  discountType: "percent" | "fixed";
  value: number;
  minSubtotal: number;
  description: string;
  isActive: boolean;
}

export interface ProductReview {
  id: string;
  productId: number | string;
  userName: string;
  userEmail: string;
  rating: number;
  comment: string;
  verifiedBuyer: boolean;
  createdAt: string;
}

export interface PurchaseOrder {
  id: string;
  orderNumber?: string;
  cartName: string;
  items: CartItem[];
  subtotal: number;
  taxAmount?: number;
  discount?: number;
  promoCode?: string;
  shipping: number;
  total: number;
  createdAt: string;
  status?: OrderStatus;
  rejectionReason?: string;
  shipDate?: string;
  shippedAt?: string;
  updatedAt?: string;
  shippingAddress?: string;
  notes?: string;
  deliveryLocation?: DeliveryLocation;
  contactPhone?: string;
  deliveryNote?: string;
  paymentMethod?: PaymentMethod;
  userId?: string;
  userName?: string;
  userEmail: string;
  statusHistory?: OrderStatusHistoryEntry[];
}

export interface User {
  id: string;
  name: string;
  email: string;
  role?: string;
}

export type HeroSecondaryAction = "product" | "cart" | "all";

export interface HeroSlide {
  id: string;
  discountBadge: string;
  titleLine1: string;
  titleLine2: string;
  description: string;
  image: string;
  imageAlt: string;
  primaryLabel: string;
  categoryFilter: string;
  secondaryLabel: string;
  secondaryAction: HeroSecondaryAction;
  featuredProductId?: number | string;
  featuredProductName?: string;
}

export type SortOption = "featured" | "price-asc" | "price-desc" | "newest" | "rating";
