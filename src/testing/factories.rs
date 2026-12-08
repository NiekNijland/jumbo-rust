use serde_json::{Value, json};

fn slug(title: &str) -> String {
    title.replace(' ', "-").to_lowercase()
}

/// Builds the raw product objects the client reads.
#[derive(Debug, Clone, Copy)]
pub struct ProductFactory;

impl ProductFactory {
    /// A search card (also the shape of batch results).
    #[must_use]
    pub fn card(
        sku: &str,
        title: &str,
        price_cents: u32,
        promo_price_cents: Option<u32>,
        promotions: &[Value],
    ) -> Value {
        json!({
            "sku": sku,
            "title": title,
            "subtitle": "2 L",
            "brand": "Jumbo",
            "link": format!("/producten/{}-{sku}", slug(title)),
            "image": format!("https://www.jumbo.com/dam-images/fit-in/360x360/Products/{sku}.png"),
            "weightMeasure": "ml",
            "netContent": 2000.0,
            "availability": {"isAvailable": true, "reason": null},
            "price": {
                "price": price_cents,
                "promoPrice": promo_price_cents,
                "pricePerUnit": {"price": 100, "quantity": "1", "unit": "l"},
            },
            "promotions": promotions,
        })
    }

    /// A product promotion with one tag.
    #[must_use]
    pub fn promotion(id: &str, tag: &str) -> Value {
        json!({
            "id": id,
            "tags": [{"text": tag}],
            "start": {"iso": "2026-12-02T00:01:00+01:00"},
            "end": {"iso": "2026-12-27T23:59:59+01:00"},
        })
    }

    /// A product detail: the card plus EAN, categories, ingredients, allergens, nutrition and
    /// more.
    #[must_use]
    pub fn detail(sku: &str, title: &str, price_cents: u32) -> Value {
        let mut product = Self::card(sku, title, price_cents, None, &[]);

        if let Some(map) = product.as_object_mut() {
            let extra = json!({
                "ean": "8717228611803",
                "rootCategory": "Zuivel, boter en eieren",
                "categories": [{
                    "id": "SG8",
                    "name": "Zuivel, boter en eieren",
                    "path": "/producten/zuivel,-boter-en-eieren/",
                }],
                "ingredients": ["Halfvolle MELK"],
                "storage": "Gekoeld bewaren (max. 7\u{b0}C).",
                "productAllergens": {"contains": ["melk", "lactose"], "mayContain": []},
                "nutritionsTable": {
                    "columns": ["Voedingswaarden", "Per 100 g"],
                    "rows": [["Energie", "200.0 kJ"], ["", "48.0 kCal"]],
                },
                "nutriScore": null,
                "images": [{
                    "image": format!(
                        "https://www.jumbo.com/dam-images/fit-in/720x720/Products/{sku}_1.png"
                    ),
                    "type": "IDShot",
                }],
                "manufacturer": {
                    "address": "Jumbo Supermarkten B.V.",
                    "phone": "0800-0220161",
                    "website": "Jumbo.com",
                },
                "quantityDetails": {
                    "maxAmount": 99.0,
                    "minAmount": 1.0,
                    "stepAmount": 1.0,
                    "defaultAmount": 1.0,
                },
            });
            if let Value::Object(extra) = extra {
                map.extend(extra);
            }
        }

        product
    }
}

/// Builds the raw store objects the client reads.
#[derive(Debug, Clone, Copy)]
pub struct StoreFactory;

impl StoreFactory {
    /// A store as listed by the near query.
    #[must_use]
    pub fn item(store_id: &str, name: &str, distance: &str) -> Value {
        let weekday = json!({"opensAt": "07:00:00.000Z", "closesAt": "19:00:00.000Z"});

        json!({
            "storeId": store_id,
            "name": name,
            "distance": distance,
            "websiteURL": format!("https://www.jumbo.com/winkel/utrecht/{}", slug(name)),
            "location": {
                "address": {
                    "street": "Vredenburg",
                    "houseNumber": "9",
                    "city": "UTRECHT",
                    "postalCode": "3511BA",
                },
                "latitude": 52.09271,
                "longitude": 5.115,
            },
            "openingHours": {
                "monday": weekday,
                "tuesday": weekday,
                "wednesday": weekday,
                "thursday": weekday,
                "friday": weekday,
                "saturday": weekday,
                "sunday": {"opensAt": "09:00:00.000Z", "closesAt": "19:00:00.000Z"},
                "exceptions": [],
            },
            "commerce": {
                "homeDelivery": {"available": false},
                "collection": {"available": false},
                "inStore": {"available": false},
            },
            "facilities": {"locationType": "SUPERMARKET"},
        })
    }

    /// A store as returned by the detail query: no distance, a phone number and all
    /// facilities.
    #[must_use]
    pub fn detail(store_id: &str, name: &str) -> Value {
        let mut store = Self::item(store_id, name, "0");

        if let Some(map) = store.as_object_mut() {
            map.remove("distance");
            map.insert("contact".to_owned(), json!({"phoneNumber": "0302027460"}));
            map.insert(
                "facilities".to_owned(),
                json!({
                    "locationType": "SUPERMARKET",
                    "pickUpType": "NONE",
                    "parking": "NO_INFO",
                    "pharmacy": false,
                    "selfScan": true,
                    "selfCheckout": false,
                }),
            );
        }

        store
    }
}

/// Builds the raw promotion objects the client reads.
#[derive(Debug, Clone, Copy)]
pub struct PromotionFactory;

impl PromotionFactory {
    /// A promotion period with the given promotions (one summary when the list is empty).
    #[must_use]
    pub fn runtime(id: &str, title: &str, promotions: &[Value]) -> Value {
        let promotions = if promotions.is_empty() {
            vec![Self::summary("3022915", "Alle Wapenaer 48+ kaas stukken")]
        } else {
            promotions.to_vec()
        };

        json!({
            "id": id,
            "title": title,
            "shortTitle": "Nu geldig",
            "sections": [{"promotions": promotions}],
        })
    }

    /// A promotion as listed in a period.
    #[must_use]
    pub fn summary(id: &str, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "subtitle": null,
            "tags": [{"text": "1+1 gratis"}],
            "url": format!("/aanbiedingen/alle-wapenaer-48+-kaas-stukken/{id}"),
        })
    }

    /// A promotion detail with the given product skus.
    #[must_use]
    pub fn detail(id: &str, skus: &[&str]) -> Value {
        let products: Vec<Value> = skus.iter().map(|sku| json!({"sku": sku})).collect();

        json!({
            "id": id,
            "title": "Alle Wapenaer 48+ kaas stukken",
            "group": "Week",
            "isKiesAndMix": false,
            "url": format!("/aanbiedingen/alle-wapenaer-48+-kaas-stukken/{id}"),
            "start": {"iso": "2026-12-02T00:01:00+01:00"},
            "end": {"iso": "2026-12-08T23:59:59+01:00"},
            "tags": [{"text": "1+1 gratis"}],
            "products": products,
        })
    }
}

/// Builds the raw recipe objects the client reads.
#[derive(Debug, Clone, Copy)]
pub struct RecipeFactory;

impl RecipeFactory {
    /// A recipe as listed in a search.
    #[must_use]
    pub fn summary(id: &str, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "time": 20,
            "link": format!("/recepten/{}-{id}", slug(title)),
            "numberOfIngredients": 13,
            "numberOfPersons": 4,
            "calories": 0,
            "course": "hoofdgerecht",
            "rating": {"count": 0, "value": 0},
        })
    }

    /// A recipe detail with two ingredients, one linked to a product.
    #[must_use]
    pub fn detail(id: &str, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "description": "Linguine met coquilles",
            "time": 20,
            "course": "hoofdgerecht",
            "dishType": "pasta",
            "numberOfPersons": 4,
            "fullImageUrl": format!("https://recipe-service.prod.cloud.jumbo.com/recipes/{id}/image_560x560"),
            "link": format!("/recepten/{}-{id}", slug(title)),
            "instructions": ["Maak de pangrattato.", "Kook de linguine."],
            "cookingTip": "",
            "kitchenUtensils": [],
            "ingredients": [
                {
                    "quantity": "320 g",
                    "name": "linguine",
                    "product": {
                        "sku": "83575ZK",
                        "title": "Grand'Italia Linguine all'Uovo 500 g",
                        "price": {"price": 249, "promoPrice": null},
                    },
                },
                {"quantity": "20 stuks", "name": "coquilles", "product": null},
            ],
        })
    }
}
