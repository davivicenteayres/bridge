p = "tauri/host/src/program.rs"
t = open(p, encoding="utf-8").read()
a = "        tokio::spawn(asks_as_the_accounts_do(place.to_string()));\n"
assert t.count(a) == 1
t = t.replace(a, a + """        let relayed = endpoint.clone();
        tokio::spawn(async move {
            relayed.online().await;
            say("relé ligado.");
        });
""")
open(p, "w", encoding="utf-8", newline="\n").write(t)
