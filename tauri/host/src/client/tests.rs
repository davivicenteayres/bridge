use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use serde_json::Value;

use super::*;

struct Gives {
    nonce: String,
}

impl Line for Gives {
    async fn call(&self, call: Call) -> Option<Said> {
        assert_eq!(call.path, "/v1/nonce");
        Some(Said {
            is_good: true,
            body: self.nonce.clone().into_bytes(),
        })
    }
}

fn contract() -> Value {
    serde_json::from_str(include_str!("../../../../Tests/shared/accounts/cases.json")).unwrap()
}

#[tokio::test]
async fn every_request_goes_as_the_contract_says() {
    let contract = contract();
    let name = contract["server"].as_str().unwrap();
    let key = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
    let ours = MachineId::new(key.public_key().as_ref().try_into().unwrap());
    assert_eq!(contract["seed"], "01".repeat(32));
    assert_eq!(contract["from"], ours.to_string());
    let sign = |text: &str| key.sign(text.as_bytes()).as_ref().to_vec();
    let requests = contract["requests"].as_array().unwrap();
    for asked in requests {
        let word = |name: &str| asked[name].as_str().unwrap();
        let (action, body, nonce) = (word("action"), word("body"), word("nonce"));
        let text = signed_text(name, ours, action, body.as_bytes(), nonce);
        assert_eq!(hex(&sign(&text)), word("signature"), "{action}");
        if body != "{}" {
            continue;
        }
        let nonce = nonce.to_owned();
        let server = Server::new(Gives { nonce }, name.to_owned(), ours, sign);
        let call = server.signed(action, &Nothing {}).await.unwrap();
        let signed = call.signed.unwrap();
        assert_eq!(call.path, format!("/v1/{action}"));
        assert_eq!(signed.from, ours.to_string());
        assert_eq!(signed.nonce, word("nonce"));
        assert_eq!(signed.signature, word("signature"), "{action}");
        assert_eq!(signed.body, b"{}");
    }
}
