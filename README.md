# openspend

Cost intelligence for AI coding agents. Not another tracker.

Dozens of tools tell you _"you spent $X."_ Zero tools tell you _"here's how to spend less."_ `openspend` is the first tool that does the latter.

```
openspend analyze
```

```
============================================================
  openspend  |  Cost Intelligence for AI Coding Agents
============================================================

--- YOUR SPEND (Last 30 Days) ---

  Total: $247.83 across 312 sessions
  Daily average: $8.26

  By Model:
    claude-opus-4-6      $198.40  (80.1%)  248 sessions
    claude-sonnet-4-6     $49.43  (19.9%)   64 sessions

--- YOUR WASTE (Optimization Opportunities) ---

  [CRITICAL] Model Mismatch - $63.40/mo savings
  73 of 248 Opus sessions were Simple-complexity tasks.
  Action: Set default model to Sonnet for simple tasks.

  [WARNING] Cache Efficiency Below Target - $42.10/mo savings
  Your cache hit rate is 54% (target: 70%+).
  Action: Place static content before dynamic in CLAUDE.md.

--- YOUR SAVINGS (Summary) ---

  Current monthly spend:    $247.83
  Optimized spend:          $82.83
  Estimated savings:        $165.00/mo (66.6%)
```

## Install

```bash
cargo install openspend
```

Or download a pre-built binary from [Releases](https://github.com/fermanjj/openspend/releases).

## Usage

```bash
# Full analysis with recommendations
openspend analyze

# Filter to last 7 days
openspend analyze --days 7

# Filter to a specific project
openspend analyze --project myapp

# JSON output for scripting
openspend analyze --json

# List recent sessions
openspend sessions --sort cost --limit 10

# Update pricing data
openspend update-pricing
```

## How It Works

openspend reads local session files from `~/.claude/projects/` (and `~/.codex/sessions/`), calculates costs using embedded [LiteLLM](https://github.com/BerriAI/litellm) pricing data, and runs 7 analyzers to find optimization opportunities:

| Analyzer | What it detects |
|----------|----------------|
| **Model Mismatch** | Opus used for tasks Sonnet handles equally well |
| **Cache Efficiency** | Low cache hit rates and cache-breaking patterns |
| **Context Bloat** | Oversized initial context and abnormal growth |
| **Retry Detector** | Wasteful retry/spin cycles |
| **Cost Spikes** | Statistically anomalous expensive sessions |
| **Billing Advisor** | API vs subscription plan comparison |
| **Cost Forecast** | EWMA-based spend projection |

## What Makes This Different

| Feature | ccusage / CodexBar | openspend |
|---------|--------------------|-----------|
| Cost tracking | Yes                | Yes |
| Actionable recommendations | No                 | Yes |
| Model mismatch detection | No                 | Yes |
| Cache efficiency analysis | No                 | Yes |
| Spend forecasting | No                 | Yes |
| Subscription comparison | No                 | Yes |

## Configuration

Optional config at `~/.config/openspend/config.toml`:

```toml
[analysis]
default_days = 30

[analyzers.model_mismatch]
simple_max_avg_output_tokens = 500
simple_max_turns = 3

[analyzers.cache_efficiency]
target_hit_rate = 0.70

[analyzers.cost_spike]
tukey_multiplier = 1.5
```

See `openspend config` for all current settings.

## Supported Providers

- **Claude Code** - Reads from `~/.claude/projects/`
- **Codex CLI** - Reads from `~/.codex/sessions/` (coming soon)

## Privacy

`openspend` runs entirely locally. No network access except the optional `update-pricing` command. No accounts, no telemetry, no cloud services. Your session data never leaves your machine.

## License

MIT
