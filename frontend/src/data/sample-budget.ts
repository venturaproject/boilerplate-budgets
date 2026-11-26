import type { Category } from "../types";

// Illustrative content only; persisted budget records are not implemented yet.
export const sampleCategories: Category[] = [
  { name: "Vivienda", planned_minor: 95_000, spent_minor: 95_000, color: "#8b7cf6" },
  { name: "Alimentación", planned_minor: 42_000, spent_minor: 28_642, color: "#f3a65a" },
  { name: "Transporte", planned_minor: 18_000, spent_minor: 9_280, color: "#54b8a5" },
  { name: "Restaurantes", planned_minor: 16_000, spent_minor: 12_450, color: "#e8799a" },
  { name: "Suscripciones", planned_minor: 6_500, spent_minor: 4_899, color: "#6b9ee8" },
  { name: "Salud", planned_minor: 10_000, spent_minor: 0, color: "#8dbb70" },
  { name: "Ocio", planned_minor: 14_000, spent_minor: 3_200, color: "#e6c454" },
];
