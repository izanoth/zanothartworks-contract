
use near_contract_standards::non_fungible_token::approval::NonFungibleTokenApproval;
use near_contract_standards::non_fungible_token::core::{
    NonFungibleTokenCore, NonFungibleTokenResolver,
};
use near_contract_standards::non_fungible_token::enumeration::NonFungibleTokenEnumeration;
use near_contract_standards::non_fungible_token::metadata::{
    NFTContractMetadata, NonFungibleTokenMetadataProvider, TokenMetadata,
};
use near_contract_standards::non_fungible_token::NonFungibleToken;
use near_contract_standards::non_fungible_token::{Token, TokenId};

use near_sdk::borsh::{self, BorshDeserialize, BorshSerialize};
use near_sdk::collections::{LazyOption, UnorderedMap};
use near_sdk::json_types::U128;
use near_sdk::serde::{Deserialize, Serialize};
use near_sdk::serde_json::{self, Value};
use near_sdk::{
    env, near, require, AccountId, BorshStorageKey, Gas, NearToken,
    PanicOnDefault, Promise, PromiseOrValue,
};

use schemars::{
    r#gen::SchemaGenerator,
    schema::{InstanceType, Schema, SchemaObject},
    JsonSchema,
};

use std::collections::HashMap;

// -----------------------------------------------------------------------------
// Configuration
// -----------------------------------------------------------------------------

const DATA_IMAGE_SVG: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxMDI0IiBoZWlnaHQ9IjEwMjQiIHZpZXdCb3g9IjAgMCAxMDI0IDEwMjQiPjxnIHRyYW5zZm9ybT0ibWF0cml4KDEuMTAxMzIgMCAwIDEuMTUzMjcgLTUxLjc3OSAtNzguNDA1KSI+PHBhdGggZD0iTTQ1MS41IDU0Mi4xMTF2MTEuMDQ1aDYyLjg0NnYtMTIuNTk1YTI5IDI5IDAgMCAxLTIuMzQ2LjE1OCAyOC43MiAyOC43MiAwIDAgMS0yOC41MzMtMjYuMzU0WiIgc3R5bGU9Im9wYWNpdHk6MTtmaWxsOiMwMDA7c3Ryb2tlOm5vbmU7c3Ryb2tlLXdpZHRoOjUuMzQxO3N0cm9rZS1saW5lam9pbjpyb3VuZDtzdHJva2UtZGFzaGFycmF5Om5vbmU7c3Ryb2tlLW9wYWNpdHk6MSIvPjxwYXRoIGQ9Ik00NTQuMyA1NDMuMDM3aDExNS40MDF2MjYuNjY5SDQ1NC4zeiIgc3R5bGU9Im9wYWNpdHk6MTtmaWxsOiMwMDA7c3Ryb2tlOiMwMDA7c3Ryb2tlLXdpZHRoOjUuMTE0MztzdHJva2UtbGluZWpvaW46cm91bmQ7c3Ryb2tlLWRhc2hhcnJheTpub25lO3N0cm9rZS1vcGFjaXR5OjEiLz48cGF0aCBkPSJNNDUxLjUgNTQyLjExMXYxMS4wNDVoNjIuODQ2di0xMi41OTVhMjkgMjkgMCAwIDEtMi4zNDYuMTU4IDI4LjcyIDI4LjcyIDAgMCAxLTI4LjUzMy0yNi4zNTRaIiBzdHlsZT0ib3BhY2l0eToxO2ZpbGw6IzAwMDtzdHJva2U6bm9uZTtzdHJva2Utd2lkdGg6NS4zNDE7c3Ryb2tlLWxpbmVqb2luOnJvdW5kO3N0cm9rZS1kYXNoYXJyYXk6bm9uZTtzdHJva2Utb3BhY2l0eToxIiB0cmFuc2Zvcm09InJvdGF0ZSgxODAgNTExLjkxIDUxMS45NCkiLz48cGF0aCBkPSJNNDU0LjMgNTQzLjAzN2gxMTUuNDAxdjI2LjY2OUg0NTQuM3oiIHN0eWxlPSJvcGFjaXR5OjE7ZmlsbDojMDAwO3N0cm9rZTojMDAwO3N0cm9rZS13aWR0aDo1LjExNDM7c3Ryb2tlLWxpbmVqb2luOnJvdW5kO3N0cm9rZS1kYXNoYXJyYXk6bm9uZTtzdHJva2Utb3BhY2l0eToxIiB0cmFuc2Zvcm09InJvdGF0ZSgxODAgNTExLjkxIDUxMS45NCkiLz48Y2lyY2xlIGN4PSI1MTIiIGN5PSI1MTIiIHI9IjE5LjUiIHN0eWxlPSJvcGFjaXR5OjE7ZmlsbDojMDAwO3N0cm9rZTpub25lO3N0cm9rZS13aWR0aDo1LjU1MTA1O3N0cm9rZS1saW5lam9pbjpyb3VuZDtzdHJva2UtZGFzaGFycmF5Om5vbmU7c3Ryb2tlLW9wYWNpdHk6MSIvPjwvZz48L3N2Zz4=";

const PAYMENT_COUNTER_KEY: &[u8] =
    b"zanothartworks:payment-counter:v1";

const PAYMENT_PREFIX: &[u8] =
    b"zanothartworks:payment:v1:";

const PAYMENT_CALLBACK_GAS: Gas = Gas::from_tgas(20);

// -----------------------------------------------------------------------------
// NEP-199 Payout
// -----------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(crate = "near_sdk::serde")]
pub struct Payout {
    pub payout: HashMap<AccountId, U128>,
}

impl JsonSchema for Payout {
    fn schema_name() -> String {
        "Payout".to_string()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = SchemaObject::default();
        schema.instance_type = Some(InstanceType::Object.into());

        let mut properties = schemars::Map::new();

        properties.insert(
            "payout".to_string(),
            generator.subschema_for::<HashMap<AccountId, String>>(),
        );

        schema.object = Some(Box::new(
            schemars::schema::ObjectValidation {
                properties,
                ..Default::default()
            },
        ));

        Schema::Object(schema)
    }
}

// -----------------------------------------------------------------------------
// Marketplace listing
// -----------------------------------------------------------------------------

#[derive(BorshDeserialize, BorshSerialize)]
pub struct NftListing {
    pub seller_id: AccountId,
    pub price_yocto: u128,
}

// -----------------------------------------------------------------------------
// Payment records
// -----------------------------------------------------------------------------

#[derive(
    BorshDeserialize,
    BorshSerialize,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    JsonSchema,
)]
#[borsh(crate = "near_sdk::borsh")]
#[serde(crate = "near_sdk::serde")]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Completed,
    Failed,
    PartiallyFailed,
    NeedsReconciliation,
}

#[derive(
    BorshDeserialize,
    BorshSerialize,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    JsonSchema,
)]
#[borsh(crate = "near_sdk::borsh")]
#[serde(crate = "near_sdk::serde")]
#[serde(rename_all = "snake_case")]
pub enum PaymentTransferStatus {
    Pending,
    Succeeded,
    Failed,
}

#[derive(
    BorshDeserialize,
    BorshSerialize,
    Serialize,
    Deserialize,
    Clone,
    Debug,
    JsonSchema,
)]
#[borsh(crate = "near_sdk::borsh")]
#[serde(crate = "near_sdk::serde")]
pub struct PaymentTransfer {
    #[schemars(with = "String")]
    pub account_id: AccountId,

    pub amount_yocto: String,
    pub status: PaymentTransferStatus,
}

#[derive(
    BorshDeserialize,
    BorshSerialize,
    Serialize,
    Deserialize,
    Clone,
    Debug,
    JsonSchema,
)]
#[borsh(crate = "near_sdk::borsh")]
#[serde(crate = "near_sdk::serde")]
pub struct PaymentRecord {
    pub payment_id: String,

    #[schemars(with = "String")]
    pub buyer_id: AccountId,

    #[schemars(with = "String")]
    pub seller_id: AccountId,

    pub token_id: TokenId,
    pub amount_yocto: String,
    pub created_at_ns: u64,
    pub status: PaymentStatus,
    pub payouts: Vec<PaymentTransfer>,
}

// -----------------------------------------------------------------------------
// Storage helpers
// -----------------------------------------------------------------------------

fn payment_storage_key(payment_id: &str) -> Vec<u8> {
    let mut key = PAYMENT_PREFIX.to_vec();

    key.extend_from_slice(payment_id.as_bytes());

    key
}

fn next_payment_id() -> String {
    let current = env::storage_read(PAYMENT_COUNTER_KEY)
        .map(|bytes| {
            u64::try_from_slice(&bytes)
                .expect("Invalid payment counter")
        })
        .unwrap_or(0);

    let next = current
        .checked_add(1)
        .expect("Payment counter overflow");

    let serialized = borsh::to_vec(&next)
        .expect("Failed to serialize payment counter");

    env::storage_write(
        PAYMENT_COUNTER_KEY,
        &serialized,
    );

    format!("{}:{}", env::current_account_id(), next)
}

fn save_payment_record(record: &PaymentRecord) {
    let key = payment_storage_key(&record.payment_id);

    let serialized = borsh::to_vec(record)
        .expect("Failed to serialize payment record");

    env::storage_write(&key, &serialized);
}

fn load_payment_record(
    payment_id: &str,
) -> Option<PaymentRecord> {
    env::storage_read(&payment_storage_key(payment_id))
        .map(|bytes| {
            PaymentRecord::try_from_slice(&bytes)
                .expect("Invalid payment record")
        })
}

// -----------------------------------------------------------------------------
// NEP-297 events
// -----------------------------------------------------------------------------

fn emit_event(event_name: &str, data: Value) {
    let event = serde_json::json!({
        "standard": "zanothartworks",
        "version": "1.0.0",
        "event": event_name,
        "data": data
    });

    env::log_str(
        &format!("EVENT_JSON:{}", event),
    );
}

fn emit_payment_event(
    event_name: &str,
    record: &PaymentRecord,
) {
    let data = serde_json::to_value(record)
        .expect("Failed to serialize payment event");

    emit_event(
        event_name,
        serde_json::json!([data]),
    );
}

// -----------------------------------------------------------------------------
// Storage keys
// -----------------------------------------------------------------------------

#[derive(BorshStorageKey)]
#[near]
enum StorageKey {
    NonFungibleToken,
    Metadata,
    TokenMetadata,
    Enumeration,
    Approval,
    Listings,
    Royalties,
}

// -----------------------------------------------------------------------------
// Contract
// -----------------------------------------------------------------------------

#[derive(PanicOnDefault)]
#[near(contract_state)]
pub struct Contract {
    tokens: NonFungibleToken,
    metadata: LazyOption<NFTContractMetadata>,

    listings: UnorderedMap<TokenId, NftListing>,

    /// Per-token royalty recipients and their basis-point shares.
    royalties: UnorderedMap<TokenId, HashMap<AccountId, u32>>,
}

// -----------------------------------------------------------------------------
// Initialization
// -----------------------------------------------------------------------------

#[near]
impl Contract {
    #[init]
    pub fn new_default_meta(owner_id: AccountId) -> Self {
        Self::new(
            owner_id,
            NFTContractMetadata {
                spec: "nft-1.0.0".to_string(),
                name: "Zanoth Artworks".to_string(),
                symbol: "ZNT".to_string(),
                icon: Some(DATA_IMAGE_SVG.to_string()),
                base_uri: None,
                reference: None,
                reference_hash: None,
            },
        )
    }

    #[init]
    pub fn new(
        owner_id: AccountId,
        metadata: NFTContractMetadata,
    ) -> Self {
        require!(
            !env::state_exists(),
            "Already initialized"
        );

        metadata.assert_valid();

        Self {
            tokens: NonFungibleToken::new(
                StorageKey::NonFungibleToken,
                owner_id,
                Some(StorageKey::TokenMetadata),
                Some(StorageKey::Enumeration),
                Some(StorageKey::Approval),
            ),

            metadata: LazyOption::new(
                StorageKey::Metadata,
                Some(&metadata),
            ),

            listings: UnorderedMap::new(
                StorageKey::Listings,
            ),

            royalties: UnorderedMap::new(
                StorageKey::Royalties,
            ),
        }
    }

    // -------------------------------------------------------------------------
    // Payment scheduling
    // -------------------------------------------------------------------------

    fn schedule_payment(
        &self,
        record: &PaymentRecord,
        transfer_indices: Vec<u32>,
    ) -> Promise {
        require!(
            !transfer_indices.is_empty(),
            "No transfers to execute"
        );

        let mut transfers = transfer_indices
            .iter()
            .map(|index| {
                let transfer = record
                    .payouts
                    .get(*index as usize)
                    .expect("Invalid payout index");

                let amount = transfer
                    .amount_yocto
                    .parse::<u128>()
                    .expect("Invalid payout amount");

                Promise::new(transfer.account_id.clone())
                    .transfer(
                        NearToken::from_yoctonear(amount),
                    )
            });

        let first = transfers
            .next()
            .expect("No transfers to execute");

        // All beneficiary transfers execute independently.
        // The aggregate promise waits for every transfer.
        let aggregate = transfers.fold(
            first,
            |previous, current| previous.and(current),
        );

        aggregate.then(
            Self::ext_self()
                .with_static_gas(PAYMENT_CALLBACK_GAS)
                .on_payment_settled(
                    record.payment_id.clone(),
                    transfer_indices,
                ),
        )
    }

    // -------------------------------------------------------------------------
    // NFT listing
    // -------------------------------------------------------------------------

    #[payable]
    pub fn nft_list(
        &mut self,
        token_id: TokenId,
        price_yocto: U128,
        perpetual_royalties: Option<HashMap<AccountId, u32>>,
    ) {
        assert_eq!(
            env::attached_deposit().as_yoctonear(),
            1,
            "Requires attached deposit of exactly 1 yoctoNEAR"
        );

        require!(
            price_yocto.0 > 0,
            "Price must be greater than zero"
        );

        let seller_id = env::predecessor_account_id();

        assert_eq!(
            seller_id,
            self.tokens.owner_id,
            "Unauthorized"
        );

        self.tokens
            .nft_token(token_id.clone())
            .expect("Token does not exist");

        let royalties = perpetual_royalties
            .unwrap_or_default();

        self.validate_royalties(&royalties);

        self.royalties.insert(
            &token_id,
            &royalties,
        );

        self.listings.insert(
            &token_id,
            &NftListing {
                seller_id: seller_id.clone(),
                price_yocto: price_yocto.0,
            },
        );

        emit_event(
            "nft_listed",
            serde_json::json!([{
                "token_id": token_id,
                "seller_id": seller_id,
                "price_yocto": price_yocto.0.to_string(),
                "royalties": royalties,
                "listed_at_ns": env::block_timestamp().to_string()
            }]),
        );
    }

    // -------------------------------------------------------------------------
    // Mint and list
    // -------------------------------------------------------------------------

    #[payable]
    pub fn nft_mint_batch_list(
        &mut self,
        token_id: TokenId,
        token_owner_id: AccountId,
        token_metadata: TokenMetadata,
        price_yocto: U128,
        perpetual_royalties: Option<HashMap<AccountId, u32>>,
    ) -> Token {
        assert_eq!(
            env::predecessor_account_id(),
            self.tokens.owner_id,
            "Unauthorized"
        );

        require!(
            price_yocto.0 > 0,
            "Price must be greater than zero"
        );

        let royalties = perpetual_royalties
            .unwrap_or_default();

        self.validate_royalties(&royalties);

        let token = self.tokens.internal_mint(
            token_id.clone(),
            token_owner_id,
            Some(token_metadata),
        );

        self.royalties.insert(
            &token_id,
            &royalties,
        );

        self.listings.insert(
            &token_id,
            &NftListing {
                seller_id: token.owner_id.clone(),
                price_yocto: price_yocto.0,
            },
        );

        emit_event(
            "nft_listed",
            serde_json::json!([{
                "token_id": token_id,
                "seller_id": token.owner_id,
                "price_yocto": price_yocto.0.to_string(),
                "royalties": royalties,
                "listed_at_ns": env::block_timestamp().to_string()
            }]),
        );

        token
    }

    #[private]
    pub fn nft_mint_batch_list_callback(
        &mut self,
        #[callback_result]
        call_result: Result<(), near_sdk::PromiseError>,
    ) -> bool {
        if call_result.is_err() {
            env::log_str("nft_mint_batch_list failed");
            false
        } else {
            env::log_str("nft_mint_batch_list was successful!");
            true
        }
    }

    // -------------------------------------------------------------------------
    // NEP-199 payout view
    // -------------------------------------------------------------------------

    pub fn nft_payout(
        &self,
        token_id: TokenId,
        balance: U128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        self.calculate_payout(
            &token_id,
            balance.0,
            max_len_payout,
        )
    }

    // -------------------------------------------------------------------------
    // NEP-199 transfer payout
    // -------------------------------------------------------------------------

    #[payable]
    pub fn nft_transfer_payout(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
        balance: U128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        assert_eq!(
            env::attached_deposit().as_yoctonear(),
            1,
            "Requires attached deposit of exactly 1 yoctoNEAR"
        );

        let payout = self.calculate_payout(
            &token_id,
            balance.0,
            max_len_payout,
        );

        self.tokens.nft_transfer(
            receiver_id,
            token_id,
            approval_id,
            memo,
        );

        payout
    }

    // -------------------------------------------------------------------------
    // Royalty validation
    // -------------------------------------------------------------------------

    fn validate_royalties(
        &self,
        royalties: &HashMap<AccountId, u32>,
    ) {
        require!(
            royalties.len() <= 9,
            "At most 9 royalty beneficiaries are supported"
        );

        let total_bps = royalties
            .values()
            .try_fold(0u32, |total, bps| {
                total.checked_add(*bps)
            })
            .expect("Royalty basis-point sum overflow");

        require!(
            total_bps <= 10_000,
            "Total royalty cannot exceed 10000 basis points"
        );
    }

    // -------------------------------------------------------------------------
    // Payout calculation
    // -------------------------------------------------------------------------

    fn calculate_payout(
        &self,
        token_id: &TokenId,
        balance: u128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        let token = self
            .tokens
            .nft_token(token_id.clone())
            .expect("Token not found");

        let seller_id = token.owner_id;

        let royalties = self
            .royalties
            .get(token_id)
            .unwrap_or_default();

        self.validate_royalties(&royalties);

        let mut payout: HashMap<AccountId, U128> =
            HashMap::new();

        let mut total_royalty_amount: u128 = 0;

        for (account_id, bps) in royalties.iter() {
            let amount =
                balance / 10_000 * (*bps as u128)
                + (balance % 10_000) * (*bps as u128) / 10_000;

            total_royalty_amount = total_royalty_amount
                .checked_add(amount)
                .expect("Payout sum overflow");

            let existing = payout
                .get(account_id)
                .map(|value| value.0)
                .unwrap_or(0);

            payout.insert(
                account_id.clone(),
                U128(
                    existing
                        .checked_add(amount)
                        .expect("Payout amount overflow"),
                ),
            );
        }

        require!(
            total_royalty_amount <= balance,
            "Royalty payout exceeds sale balance"
        );

        let seller_remainder =
            balance - total_royalty_amount;

        let existing_seller_amount = payout
            .get(&seller_id)
            .map(|value| value.0)
            .unwrap_or(0);

        payout.insert(
            seller_id,
            U128(
                existing_seller_amount
                    .checked_add(seller_remainder)
                    .expect("Seller payout amount overflow"),
            ),
        );

        if let Some(max_len) = max_len_payout {
            require!(
                payout.len() <= max_len as usize,
                "Payout exceeds max_len_payout"
            );
        }

        Payout { payout }
    }

    // -------------------------------------------------------------------------
    // NFT purchase
    // -------------------------------------------------------------------------

    #[payable]
    pub fn nft_buy(
        &mut self,
        token_id: TokenId,
        memo: Option<String>,
    ) -> Promise {
        let buyer_id = env::predecessor_account_id();

        let attached_deposit =
            env::attached_deposit().as_yoctonear();

        let listing = self
            .listings
            .get(&token_id)
            .expect("NFT is not listed for sale");

        assert_eq!(
            attached_deposit,
            listing.price_yocto,
            "Attached deposit does not match NFT price"
        );

        assert_ne!(
            buyer_id,
            listing.seller_id,
            "Seller cannot buy their own NFT"
        );

        let token = self
            .tokens
            .nft_token(token_id.clone())
            .expect("Token not found");

        assert_eq!(
            token.owner_id,
            listing.seller_id,
            "NFT owner changed after listing"
        );

        let seller_id = listing.seller_id.clone();

        // Calculate payout before modifying ownership.
        let payout = self.calculate_payout(
            &token_id,
            attached_deposit,
            Some(10),
        );

        // Convert payout to an ordered vector.
        // The same order is used to associate promise results
        // with their corresponding beneficiaries.
        let mut payouts: Vec<PaymentTransfer> =
            payout
                .payout
                .into_iter()
                .map(|(account_id, amount)| PaymentTransfer {
                    account_id,
                    amount_yocto: amount.0.to_string(),
                    status: PaymentTransferStatus::Pending,
                })
                .collect();

        payouts.sort_by(|a, b| {
            a.account_id.cmp(&b.account_id)
        });

        require!(
            !payouts.is_empty(),
            "Payout is empty"
        );

        // Generate an operational payment identifier.
        // This is NOT a blockchain transaction hash.
        let payment_id = next_payment_id();

        let record = PaymentRecord {
            payment_id: payment_id.clone(),

            buyer_id: buyer_id.clone(),
            seller_id: seller_id.clone(),

            token_id: token_id.clone(),

            amount_yocto: attached_deposit.to_string(),

            created_at_ns: env::block_timestamp(),

            status: PaymentStatus::Pending,

            payouts,
        };

        // Transfer NFT and remove listing.
        self.tokens.internal_transfer(
            &seller_id,
            &buyer_id,
            &token_id,
            None,
            memo.clone(),
        );

        self.listings.remove(&token_id);

        // Persist the payment record before scheduling transfers.
        save_payment_record(&record);

        emit_payment_event(
            "payment_initiated",
            &record,
        );

        let transfer_indices: Vec<u32> =
            (0..record.payouts.len())
                .map(|index| index as u32)
                .collect();

        // Schedule all payouts and the settlement callback.
        self.schedule_payment(
            &record,
            transfer_indices,
        )
    }

    // -------------------------------------------------------------------------
    // Payment settlement callback
    // -------------------------------------------------------------------------

    #[private]
    pub fn on_payment_settled(
        &mut self,
        payment_id: String,
        transfer_indices: Vec<u32>,
    ) -> bool {
        let mut record = load_payment_record(&payment_id)
            .expect("Payment not found");

        let result_count =
            env::promise_results_count() as usize;

        // Do not guess the result association if the runtime
        // returns an unexpected number of results.
        if result_count != transfer_indices.len() {
            record.status =
                PaymentStatus::NeedsReconciliation;

            save_payment_record(&record);

            emit_payment_event(
                "payment_needs_reconciliation",
                &record,
            );

            return false;
        }
        
        let mut unexpected_result = false;

        for (result_index, payout_index) in
            transfer_indices.iter().enumerate()
        {
            let transfer = record
                .payouts
                .get_mut(*payout_index as usize)
                .expect("Invalid payout index");

            match env::promise_result_checked(result_index as u64, 0) {
                Ok(_) => {
                    transfer.status = PaymentTransferStatus::Succeeded;
                }
                Err(near_sdk::PromiseError::Failed) => {
                    transfer.status = PaymentTransferStatus::Failed;
                }
                Err(near_sdk::PromiseError::TooLong(_)) => {
                    unexpected_result = true;
                }
                Err(_) => {
                    unexpected_result = true;
                }
            }
        }

        let succeeded = record.payouts.iter().filter(
            |transfer| {
                transfer.status
                    == PaymentTransferStatus::Succeeded
            },
        ).count();

        let failed = record.payouts.iter().filter(
            |transfer| {
                transfer.status
                    == PaymentTransferStatus::Failed
            },
        ).count();

        let pending = record.payouts.iter().filter(
            |transfer| {
                transfer.status
                    == PaymentTransferStatus::Pending
            },
        ).count();

        record.status = if unexpected_result || pending > 0 {
            PaymentStatus::NeedsReconciliation
        } else if failed == 0 {
            PaymentStatus::Completed
        } else if succeeded == 0 {
            PaymentStatus::Failed
        } else {
            PaymentStatus::PartiallyFailed
        };

        save_payment_record(&record);

        emit_payment_event(
            "payment_settled",
            &record,
        );

        record.status == PaymentStatus::Completed
    }

    // -------------------------------------------------------------------------
    // Payment recovery
    // -------------------------------------------------------------------------

    #[payable]
    pub fn retry_failed_payment(
        &mut self,
        payment_id: String,
    ) -> Promise {
        assert_eq!(
            env::predecessor_account_id(),
            self.tokens.owner_id,
            "Unauthorized"
        );

        let mut record = load_payment_record(&payment_id)
            .expect("Payment not found");

        require!(
            record.status == PaymentStatus::Failed
                || record.status == PaymentStatus::PartiallyFailed,
            "Payment cannot be retried in its current state"
        );

        // Only transfers explicitly marked as failed
        // are eligible for retry.
        let transfer_indices: Vec<u32> =
            record
                .payouts
                .iter()
                .enumerate()
                .filter_map(|(index, transfer)| {
                    if transfer.status
                        == PaymentTransferStatus::Failed
                    {
                        Some(index as u32)
                    } else {
                        None
                    }
                })
                .collect();

        require!(
            !transfer_indices.is_empty(),
            "No failed transfers to retry"
        );

        // Mark only the selected transfers as pending.
        for index in transfer_indices.iter() {
            let transfer = record
                .payouts
                .get_mut(*index as usize)
                .expect("Invalid payout index");

            transfer.status =
                PaymentTransferStatus::Pending;
        }

        record.status = PaymentStatus::Pending;

        save_payment_record(&record);

        emit_payment_event(
            "payment_retry_requested",
            &record,
        );

        self.schedule_payment(
            &record,
            transfer_indices,
        )
    }

    // -------------------------------------------------------------------------
    // Payment recovery / audit view
    // -------------------------------------------------------------------------

    pub fn get_payment(
        &self,
        payment_id: String,
    ) -> Option<PaymentRecord> {
        load_payment_record(&payment_id)
    }
}

// -----------------------------------------------------------------------------
// NEP-171 core
// -----------------------------------------------------------------------------

#[near]
impl NonFungibleTokenCore for Contract {
    #[payable]
    fn nft_transfer(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
    ) {
        self.tokens.nft_transfer(
            receiver_id,
            token_id,
            approval_id,
            memo,
        );
    }

    #[payable]
    fn nft_transfer_call(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
        msg: String,
    ) -> PromiseOrValue<bool> {
        self.tokens.nft_transfer_call(
            receiver_id,
            token_id,
            approval_id,
            memo,
            msg,
        )
    }

    fn nft_token(
        &self,
        token_id: TokenId,
    ) -> Option<Token> {
        self.tokens.nft_token(token_id)
    }
}

// -----------------------------------------------------------------------------
// NEP-171 resolver
// -----------------------------------------------------------------------------

#[near]
impl NonFungibleTokenResolver for Contract {
    #[private]
    fn nft_resolve_transfer(
        &mut self,
        previous_owner_id: AccountId,
        receiver_id: AccountId,
        token_id: TokenId,
        approved_account_ids: Option<HashMap<AccountId, u64>>,
    ) -> bool {
        self.tokens.nft_resolve_transfer(
            previous_owner_id,
            receiver_id,
            token_id,
            approved_account_ids,
        )
    }
}

// -----------------------------------------------------------------------------
// NEP-178 approval
// -----------------------------------------------------------------------------

#[near]
impl NonFungibleTokenApproval for Contract {
    #[payable]
    fn nft_approve(
        &mut self,
        token_id: TokenId,
        account_id: AccountId,
        msg: Option<String>,
    ) -> Option<Promise> {
        self.tokens.nft_approve(
            token_id,
            account_id,
            msg,
        )
    }

    #[payable]
    fn nft_revoke(
        &mut self,
        token_id: TokenId,
        account_id: AccountId,
    ) {
        self.tokens.nft_revoke(
            token_id,
            account_id,
        );
    }

    #[payable]
    fn nft_revoke_all(
        &mut self,
        token_id: TokenId,
    ) {
        self.tokens.nft_revoke_all(token_id);
    }

    fn nft_is_approved(
        &self,
        token_id: TokenId,
        approved_account_id: AccountId,
        approval_id: Option<u64>,
    ) -> bool {
        self.tokens.nft_is_approved(
            token_id,
            approved_account_id,
            approval_id,
        )
    }
}

// -----------------------------------------------------------------------------
// NEP-181 enumeration
// -----------------------------------------------------------------------------

#[near]
impl NonFungibleTokenEnumeration for Contract {
    fn nft_total_supply(&self) -> U128 {
        self.tokens.nft_total_supply()
    }

    fn nft_tokens(
        &self,
        from_index: Option<U128>,
        limit: Option<u64>,
    ) -> Vec<Token> {
        self.tokens.nft_tokens(
            from_index,
            limit,
        )
    }

    fn nft_supply_for_owner(
        &self,
        account_id: AccountId,
    ) -> U128 {
        self.tokens.nft_supply_for_owner(account_id)
    }

    fn nft_tokens_for_owner(
        &self,
        account_id: AccountId,
        from_index: Option<U128>,
        limit: Option<u64>,
    ) -> Vec<Token> {
        self.tokens.nft_tokens_for_owner(
            account_id,
            from_index,
            limit,
        )
    }
}

// -----------------------------------------------------------------------------
// NEP-177 metadata
// -----------------------------------------------------------------------------

#[near]
impl NonFungibleTokenMetadataProvider for Contract {
    fn nft_metadata(&self) -> NFTContractMetadata {
        self.metadata.get().unwrap()
    }
}
