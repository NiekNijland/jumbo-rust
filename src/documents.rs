//! The fixed GraphQL documents, verified live on 2026-12-08.
//!
//! One plain document per operation, named `Sdk<Operation>`, byte identical in every port of
//! this client and listed in the shared specification. Selection sets are minimal and part of
//! the contract: never reformat or extend them without changing all ports. Values travel as
//! variables; no document is ever built from caller input, and there is no way to run any other
//! document through the client.

/// The `SdkSearchProducts` document. Used by [`Products::search`](crate::resources::Products::search), [`Products::iterate`](crate::resources::Products::iterate) and [`Categories::products`](crate::resources::Categories::products).
pub const SEARCH_PRODUCTS: &str = "query SdkSearchProducts($input: ProductSearchInput!) {
  searchProducts(input: $input) {
    count
    start
    products {
      sku title subtitle brand link image weightMeasure netContent
      availability { isAvailable reason }
      price { price promoPrice pricePerUnit { price quantity unit } }
      promotions { id tags { text } start { iso } end { iso } }
    }
  }
}";

/// The `SdkSearchSuggestions` document. Used by [`Products::suggest`](crate::resources::Products::suggest).
pub const SEARCH_SUGGESTIONS: &str = "query SdkSearchSuggestions($input: SearchSuggestionsInput!) {
  searchSuggestions(input: $input) {
    keywords { query displayText }
  }
}";

/// The `SdkProduct` document. Used by [`Products::get`](crate::resources::Products::get).
pub const PRODUCT: &str = "query SdkProduct($sku: String!) {
  product(sku: $sku) {
    sku title subtitle brand link image weightMeasure netContent
    ean rootCategory
    categories { id name path }
    ingredients storage
    productAllergens { contains mayContain }
    nutritionsTable { columns rows }
    nutriScore { value }
    images { image type }
    manufacturer { address phone website }
    availability { isAvailable reason }
    price { price promoPrice pricePerUnit { price quantity unit } }
    promotions { id tags { text } start { iso } end { iso } }
    quantityDetails { maxAmount minAmount stepAmount defaultAmount }
  }
}";

/// The `SdkProducts` document. Used by [`Products::many`](crate::resources::Products::many).
pub const PRODUCTS: &str = "query SdkProducts($skus: [String!]!) {
  products(skus: $skus) {
    sku title subtitle brand link image weightMeasure netContent
    availability { isAvailable reason }
    price { price promoPrice pricePerUnit { price quantity unit } }
    promotions { id tags { text } start { iso } end { iso } }
  }
}";

/// The `SdkCategoriesTree` document. Used by [`Categories::tree`](crate::resources::Categories::tree).
pub const CATEGORIES_TREE: &str =
    "query SdkCategoriesTree($depth: Int!, $megaMenuEnabled: Boolean!) {
  categoriesTree(depth: $depth, megaMenuEnabled: $megaMenuEnabled) {
    name seoURL
    children { name seoURL children { name seoURL children { name seoURL } } }
  }
}";

/// The `SdkPromotionTab` document. Used by [`Promotions::current`](crate::resources::Promotions::current).
pub const PROMOTION_TAB: &str = "query SdkPromotionTab($id: String!) {
  promotionTab(id: $id) {
    id
    runtimes {
      id title shortTitle
      sections { promotions { id title subtitle tags { text } url } }
    }
  }
}";

/// The `SdkPromotion` document. Used by [`Promotions::get`](crate::resources::Promotions::get).
pub const PROMOTION: &str = "query SdkPromotion($id: String!) {
  promotion(id: $id) {
    id title group isKiesAndMix url
    start { iso } end { iso }
    tags { text }
    products { sku }
  }
}";

/// The `SdkStoresByCoordinates` document. Used by [`Stores::near`](crate::resources::Stores::near).
pub const STORES_BY_COORDINATES: &str =
    "query SdkStoresByCoordinates($input: StoresByCoordinatesInput!) {
  storesByCoordinates(input: $input) {
    totalCount totalPages page
    stores {
      storeId name distance websiteURL
      location { address { street houseNumber city postalCode } latitude longitude }
      openingHours {
        monday { opensAt closesAt } tuesday { opensAt closesAt } wednesday { opensAt closesAt }
        thursday { opensAt closesAt } friday { opensAt closesAt } saturday { opensAt closesAt }
        sunday { opensAt closesAt }
        exceptions { startsOn endsOn reason }
      }
      commerce { homeDelivery { available } collection { available } inStore { available } }
      facilities { locationType }
    }
  }
}";

/// The `SdkStore` document. Used by [`Stores::get`](crate::resources::Stores::get).
pub const STORE: &str = "query SdkStore($storeId: String!) {
  storeV2(storeId: $storeId) {
    storeId name websiteURL
    location { address { street houseNumber city postalCode } latitude longitude }
    openingHours {
      monday { opensAt closesAt } tuesday { opensAt closesAt } wednesday { opensAt closesAt }
      thursday { opensAt closesAt } friday { opensAt closesAt } saturday { opensAt closesAt }
      sunday { opensAt closesAt }
      exceptions { startsOn endsOn reason }
    }
    commerce { homeDelivery { available } collection { available } inStore { available } }
    contact { phoneNumber }
    facilities { locationType pickUpType parking pharmacy selfScan selfCheckout }
  }
}";

/// The `SdkSearchRecipes` document. Used by [`Recipes::search`](crate::resources::Recipes::search).
pub const SEARCH_RECIPES: &str = "query SdkSearchRecipes($input: RecipeSearchInput!) {
  searchRecipes(input: $input) {
    count start
    items {
      id title time link numberOfIngredients numberOfPersons calories course
      rating { count value }
    }
  }
}";

/// The `SdkRecipe` document. Used by [`Recipes::get`](crate::resources::Recipes::get).
pub const RECIPE: &str = "query SdkRecipe($id: String!, $portions: Int) {
  recipe(id: $id, portions: $portions) {
    id title description time course dishType numberOfPersons fullImageUrl link
    instructions cookingTip kitchenUtensils { id name }
    ingredients { quantity name product { sku title price { price promoPrice } } }
  }
}";

/// Every document by operation name, in specification order.
pub const ALL: [(&str, &str); 11] = [
    ("SdkSearchProducts", SEARCH_PRODUCTS),
    ("SdkSearchSuggestions", SEARCH_SUGGESTIONS),
    ("SdkProduct", PRODUCT),
    ("SdkProducts", PRODUCTS),
    ("SdkCategoriesTree", CATEGORIES_TREE),
    ("SdkPromotionTab", PROMOTION_TAB),
    ("SdkPromotion", PROMOTION),
    ("SdkStoresByCoordinates", STORES_BY_COORDINATES),
    ("SdkStore", STORE),
    ("SdkSearchRecipes", SEARCH_RECIPES),
    ("SdkRecipe", RECIPE),
];
