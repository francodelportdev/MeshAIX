# Providers

MeshAIX can use any model with the chat format of OpenAI and tools. The app keeps the connections, tests them and uses the chosen one in the chat. A terminal command measures how well a model builds.

## Connect a model

Open "Connect a model", at the top right. Pick the service, write the key, press "Show models" to pick one, and press "Test connection" before saving.

| Service | Address | Documentation |
|---|---|---|
| DeepSeek | `https://api.deepseek.com` | [First call](https://api-docs.deepseek.com/) |
| OpenAI | `https://api.openai.com/v1` | [Models](https://developers.openai.com/api/reference/resources/models/methods/list) |
| OpenRouter | `https://openrouter.ai/api/v1` | [Quickstart](https://openrouter.ai/docs/quickstart.md) |
| Ollama | `http://localhost:11434/v1` | [Compatibility](https://docs.ollama.com/api/openai-compatibility.md) |
| LM Studio | `http://localhost:1234/v1` | [Compatibility](https://lmstudio.ai/docs/developer/openai-compat) |

They were checked on 2027-01-02. To add one, add a line to `src/connection/services.ts`. Any other service works with "Another one" and its address.

- **The key** goes to the keychain of the system, and only to the server it was saved for. Without a keychain, it lasts until the app closes.
- **The test** sends one short message that asks the model to use a tool. It spends a few tokens, more if the model thinks first. "Show models" spends none.
- **Answers arrive in pieces**, with `stream` and `stream_options.include_usage`. DeepSeek, OpenAI and Ollama document both. LM Studio documents only the first, so the tokens may be missing there.
- **What is sent:** your messages, with a short list of the earlier ones, and the recipes, names and materials of the parts, only to the address of the connection in use. With a local model, nothing leaves the computer.
- **Cloud models of Ollama** have `cloud` at the end of their name and run on the internet, although the address is local. The window warns about it. A copy with another name cannot be recognized.

## Measure a model

The command sends the 10 requests of `SPEC.md` section 12 and the 3 changes to an example. It uses the real tools and the real engine.

Write the key without leaving it in the history of the terminal. In Bash:

```bash
read -rs MESHAIX_API_KEY && export MESHAIX_API_KEY
```

Then try a single request, to see what it costs:

```bash
cargo run --release -p meshaix-agent --bin quality -- \
  --address https://api.deepseek.com --model deepseek-flash --request chest
```

Without `--request`, it sends all of them. At the end, remove the key with `unset MESHAIX_API_KEY`.

| Option | What it does |
|---|---|
| `--address` | The base address of the server, without `/chat/completions` |
| `--model` | The name of the model, as the provider writes it |
| `--reasoning` | How much the model thinks: `none`, `low`, `high` or `max`. Without it, the server decides. Only checked with the documentation of DeepSeek. `results.md` says which one was used |
| `--request` | Only this request. It can be repeated: `chest`, `table`, `sword`, `barrel`, `lantern`, `shield`, `bell`, `cart`, `house`, `boat`, `edit-chest`, `edit-table`, `edit-sword` |
| `--language` | The language of the requests and of the example parts: `es`, by default, or `en` |
| `--max-tokens` | Tokens that one request can use, adding everything sent and received in every step. 200,000 by default. When it runs out, the request stops and says so |
| `--max-steps` | Answers that one request can use. 20 by default |
| `--output` | Where the results go. `quality-results` by default, which Git ignores |

### Results

Each run makes a new folder, such as `quality-results/run-1`, and each request is saved as soon as it ends:

- `results.md`: one table for the new models and another for the changes. The score, from 1 to 5, is empty: open each model in the app and write it.
- `chest.meshaix`: the model, to open it in the app.
- `chest.json`: the whole conversation, with the instructions, the tools, the errors and the warnings. It never has the key.

If the server refuses the key, the balance or the address, the rest of the requests are not sent.

### What is sent

The instructions, the requests, and the recipes and names of the parts. The key goes only in the header of each call, and never to another address. `http://` works only for a server in the same computer.

## DeepSeek

Checked in its documentation on 2027-01-01.

- Address: `https://api.deepseek.com`.
- [Models](https://api-docs.deepseek.com/quick_start/pricing): `deepseek-flash` and `deepseek-v4-pro`. Both have tools. Only the first one accepts images.
- They think before answering unless told otherwise. [`reasoning_effort`](https://api-docs.deepseek.com/guides/thinking_mode) is `none`, `low`, `high` or `max`, and `high` if nothing is sent. The connection has it as "Reasoning", and the command as `--reasoning`. The app offers it only with the address of DeepSeek, because others could refuse it. With `none`, [each answer has up to about 8,000 tokens](https://api-docs.deepseek.com/api/create-chat-completion), and 64,000 when they think. That counts as output tokens. [Their reasoning must be sent back](https://api-docs.deepseek.com/guides/thinking_mode) when there are tools, and the client does it.
- While the server is busy it sends empty lines, and it can take 10 minutes to start.

Price for each million tokens, in US dollars. Peak hours are from 01:00 to 04:00 and from 06:00 to 10:00 UTC, Monday to Friday, except Chinese holidays.

| Model | | Input | Cached input | Output |
|---|---|---|---|---|
| `deepseek-flash` | Normal | 0.15 | 0.003 | 0.60 |
| | Peak | 0.30 | 0.006 | 1.20 |
| `deepseek-v4-pro` | Normal | 0.66 | 0.022 | 1.98 |
| | Peak | 1.32 | 0.044 | 3.96 |

## Local models

Ollama, LM Studio and llama.cpp have the same format. Use their local address and leave the key empty. With Ollama, the list of models and the test of the connection were tried, with a small model that has no tools. None of them has built a model yet.
