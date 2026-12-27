# Hozo

English | [日本語](README.ja.md)

**Hozo** is a specification language designed to serve as the single source of truth (SSOT) for an application's design.

## The Name

**Hozo** (枘, pronounced *HOH-zoh*, /hozo/) is the Japanese word for a tenon: the projecting tongue cut on the end of a piece of wood so it fits into a mortise in another piece. Traditional mortise-and-tenon joinery does not match the insides of the timber—only the shapes where two pieces meet need to fit, and the structure holds together.

Hozo applies the same principle to software design. You do not write implementation bodies. Instead, you define only the shapes where parts meet.

## Philosophy: Four Primitives of Software Structure

Hozo starts from a core hypothesis: **at an extreme level of abstraction, any program can be expressed through four primitives—functions and their wiring, state reads and writes, and exception propagation.**

- **Functions (`fn`)**: Component boundaries defining inputs and outputs.
- **Wiring**: Control flow connecting functions—call order, classification branching (`classify` / `match`), concurrency (`disjoint`), and iteration (`for`).
- **State reads and writes (`state` / `read fn` / `effect fn`)**: State owned by a namespace and the leaf operations that read or mutate it (including row-level state transitions).
- **Exception propagation (`exception` / `throws` / `try`–`catch`)**: Where exceptions originate, how they propagate along call paths, and how entry points respond to them.

By writing these four aspects rigorously in a single `.hozo` specification, Hozo can statically verify the entire design and generate both the code skeleton and its test harness without needing implementation internals.

## The Value

This is what Hozo aims to provide by its v1 release (Hozo is currently unreleased at version 0.x; see [Status](#status) for what exists today).

1. **People can review and refine designs, even when an AI writes them.**
   AI and engineers author the `.hozo` text; people review and adjust the design through diagrams tailored to their work.
2. **The reviewed design directly becomes the code skeleton and test harness.**
   Call order and branching are generated as code, while functions implemented by humans or AI become interface slots. Missing implementations or required tests fail to compile.
3. **Human responsibility is clearly bounded.**
   People own the specification. Implementation bodies can be delegated to AI, while the generated harness keeps them within the specification.
4. **You can see how much each design method actually guards.**
   Every design element maps to an explicit harness level—from generated code and tests down to pure annotations—making it visible what the design enforces and what it leaves unguarded.

### Harness Levels

Hozo classifies harness strength into five levels based on where human responsibility remains:

| Level | Name | What Hozo Guarantees | What Remains Human Responsibility |
|---:|---|---|---|
| 4 | Generated | Either the implementation body or the tests verifying it are completely generated from the spec | The design only |
| 3 | Test Contract | Required test cases are determined, supplied without omission, and verified to have run | The design and the assertions inside human/AI-written tests |
| 2 | Skeleton | Code shape (types and interfaces; missing pieces fail to compile) | All correctness of implementation bodies |
| 1 | Annotation Only | No mechanical constraint (retained as design documentation) | Everything |
| 0 | Unexpressible | No place in the specification to express it | Everything (design lives outside the spec) |

Independently of these levels, **internal consistency checks**—exception and effect propagation, namespace state ownership boundaries, closed classification exhaustiveness, and row transitions—apply uniformly across the specification.

## From Design Methods to Hozo

Diagrams drawn with conventional design methods are simply different views of the same boundary shapes. In Hozo, all of them live in one language and one specification.

You can design using the method that best fits your task and preview the exact same specification as other diagrams. Most UML views (sequence, class, component) are read-only previews generated from the specification, while methods used during planning (such as use case diagrams) are intended to be editable.

Open any item below to see the diagram alongside the corresponding Hozo snippet (supporting declarations are omitted for brevity).

### Requirements, Domain, and Architecture

<details>
<summary>User stories and requirements traceability</summary>

A requirement is a named case whose description lives in its doc comment. Design elements reference the requirements they fulfill, exposing unreferenced requirements as gaps.

| Requirement | `authenticate` | `placeOrder` |
|---|---|---|
| `PRD_001` A user who is not signed in cannot place an order | ✓ | ✓ |
| `PRD_002` Placed orders appear in the user's order list | | ✓ |

```
classify Requirement of never {
  /** A user who is not signed in cannot place an order */
  PRD_001;
  /** Placed orders appear in the user's order list */
  PRD_002;
}

@prd.satisfies(Requirement.PRD_001)
fn authenticate();

@prd.satisfies(Requirement.PRD_001, Requirement.PRD_002)
export fn placeOrder();
```

**What you get**: A test slot is generated for each requirement, and `hozoc coverage-analyze` verifies that required tests actually ran. The traceability matrix can be derived directly from the spec, warning on unreferenced requirements.

</details>

<details>
<summary>Event Storming</summary>

Commands are functions (`fn`), domain events are effects (`effect fn`) named for the action with a decorator naming what happened, read models are `read fn`, and aggregates are namespaces owning state.

```mermaid
flowchart LR
  subgraph ordering
    c[placeOrder]:::command --> e[OrderPlaced]:::event --> r[ordersOf]:::read
  end
  classDef command fill:#8ecbff,color:#000
  classDef event fill:#ffb347,color:#000
  classDef read fill:#a8e6a1,color:#000
```

```
namespace ordering {
  state orders: list<Order>;

  export fn placeOrder(order: Order) {
    createOrder(order);
  }

  @prd.eventstorming.event("OrderPlaced")
  effect fn createOrder(order: Order): effects orders.post;

  read fn ordersOf(userId: string): Order[] reads orders;
}
```

**What you get**: Command wiring is generated as code. Effects and read models become implementation slots—or generated SQL queries when annotated with `@db.*`. State can only be read or written inside its owning namespace; cross-namespace state access is an error.

*Note: Policies not shown in the diagram are expressed as call order in the wiring.*

</details>

<details>
<summary>C4 model and component diagram</summary>

Components are namespaces, public interfaces are `export` functions, and dependencies are cross-namespace calls. This is another view of the exact same specification shown in the sequence diagram.

```mermaid
flowchart LR
  client --> server
  server --> store
  server --> mailer
```

```
namespace client {
  export fn order() {
    server.placeOrder();
  }
}

namespace server {
  export fn placeOrder() {
    store.saveOrder();
    mailer.send();
  }
}

namespace store {
  export fn saveOrder();
}

namespace mailer {
  export fn send();
}
```

**What you get**: Cross-namespace calls are generated as code. Calling non-exported functions or touching another namespace's state is a compile-time spec error.

</details>

<details>
<summary>Business flow and service blueprint</summary>

A business flow is a function calling use cases in sequence; swimlanes correspond to the actors of those use cases.

```mermaid
flowchart LR
  subgraph Customer
    signIn --> order --> viewOrders
  end
```

```
@prd.business.flow
export fn signInAndOrder() {
  client.signIn();
  client.order();
  client.viewOrders();
}
```

**What you get**: An E2E test harness slot is generated for each flow. The step-invocation structure is generated while humans or AI supply the test cases.

</details>

<details>
<summary>Architecture Decision Records (ADR)</summary>

Decisions are written as named cases in Hozo itself. Context and rejected alternatives live in comment tags, while status and relationships to other decisions are decorators.

> **LANG_ADR295. Only annotations can be written as tags inside a comment**
>
> - Status: Accepted
> - Amends: `LANG_ADR295`
> - Context: Otherwise, a decorator that changes behavior would take effect from inside a comment.
> - Rejected alternative: Leave it as it is.

```
/**
 * Only annotations can be written as tags inside a comment.
 *
 * @adr.context Otherwise, a decorator that changes behavior would take effect from inside a comment.
 * @adr.alternative Leave it as it is.
 */
@adr.accepted
@adr.amends(Decision200.LANG_ADR295)
LANG_ADR295;
```

**What you get**: Level-1 annotations that do not constrain runtime code, while keeping rationale linked to declarations and statically checking references and numbering.

</details>

### Data and API

<details>
<summary>ER diagram and table definitions</summary>

Tables are `state` declarations; column types, primary keys, unique constraints, and foreign keys are decorators on `model` fields.

```mermaid
erDiagram
  users ||--o{ orders : userId
  users {
    text id PK
    text email UK
    text name
  }
  orders {
    text id PK
    text userId FK
    json lines
    datetime placedAt
  }
```

```
model User {
  @db.key    @db.text id: string;
  @db.unique @db.text email: string;
  @db.text name: string;
}

model Order {
  @db.key       @db.text id: string;
  @db.ref(User) @db.text userId: string;
  @db.json lines: OrderLine[];
  @db.datetime placedAt: datetime;
}

@db.table
state users: list<User>;

@db.table
state orders: list<Order>;
```

**What you get**: SQLite schema definitions (DDL) are generated. Adding `@db.*` to `read fn` and `effect fn` generates the SQL read/write code as well.

</details>

<details>
<summary>API design</summary>

Routes are decorators on functions; where each input is parsed from is declared with field decorators on the input model.

| Method | Path | Header | Body | Response |
|---|---|---|---|---|
| `POST` | `/orders` | `Authorization` | `lines` (required) | `Order` |

```
model PlaceOrderInput {
  @http.header("Authorization") token: string?;
  @http.required @http.body lines: OrderLine[];
}

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order;
```

**What you get**: HTTP handlers and request parsing are generated. Annotating exceptions with `@http.status(...)` also generates error responses and per-exception integration tests.

</details>

### UML

<details>
<summary>Use case diagram</summary>

Actors are classification cases, and use cases are functions referencing those actors via decorators.

```mermaid
flowchart LR
  Customer([Customer])
  Customer --- signIn([signIn])
  Customer --- order([order])
  Customer --- viewOrders([viewOrders])
```

```
classify Actor of never {
  @prd.actor.human Customer;
}

@prd.usecase.of(Actor.Customer)
export fn signIn();

@prd.usecase.of(Actor.Customer)
export fn order();

@prd.usecase.of(Actor.Customer)
export fn viewOrders();
```

**What you get**: Each use case compiles to a function in code; actor tags remain non-constraining annotations.

</details>

<details>
<summary>Activity diagram and decision table</summary>

Branching is expressed via `match` over a `classify` declaration—stating *what to do in each case* without embedding conditional expressions in the specification.

```mermaid
flowchart TD
  start([authenticate]) --> c{Credential}
  c -- Presented --> s[sessionOf]
  c -- Absent --> u[throw Unauthorized]
```

```
fn authenticate(token: Token?): Session {
  return match (token by Credential) {
    Presented => sessionOf(token);
    Absent    => throw Unauthorized;
  }
}
```

**What you get**: Branching is generated as code, and any unhandled case is a spec error. Wiring also supports concurrency (`disjoint`), iteration (`for`), and exception handling (`try`–`catch`).

</details>

<details>
<summary>Sequence diagram</summary>

Lifelines correspond to namespaces and messages correspond to calls in order, while exception propagation across calls is statically computed from the specification.

```mermaid
sequenceDiagram
  participant client
  participant server
  participant store
  participant mailer
  client->>server: placeOrder
  server->>store: saveOrder
  server->>mailer: send
```

```
namespace client {
  export fn order() {
    server.placeOrder();
  }
}

namespace server {
  export fn placeOrder() {
    store.saveOrder();
    mailer.send();
  }
}

namespace store {
  export fn saveOrder();
}

namespace mailer {
  export fn send();
}
```

**What you get**: Calls are generated in the declared order, and non-exported functions cannot be invoked across namespaces.

</details>

<details>
<summary>State machine diagram and transition table</summary>

States are classification cases. Transitions are declared on effects (`effect fn`) using `on` (pre-state) and `as` (post-state).

```mermaid
stateDiagram-v2
  [*] --> AwaitingPayment: createOrder
  AwaitingPayment --> Accepted: acceptOrder
  AwaitingPayment --> Expired: expireOrder
```

```
classify Standing of Order {
  AwaitingPayment;
  Accepted;
  Expired;
}

effect fn createOrder(order: Order): effects orders.post as Standing.AwaitingPayment;
effect fn acceptOrder(order: Order on Standing.AwaitingPayment): effects orders.put as Standing.Accepted;
effect fn expireOrder(order: Order on Standing.AwaitingPayment): effects orders.put as Standing.Expired;
```

**What you get**: Calling an effect on a row not statically proven to be in the `on` state is a spec error. At runtime, the effect entry also verifies that the argument satisfies its declared state (`language.contracts.Base.EntryCheck` in `plugins/language/spec/language.hozo`).

</details>

<details>
<summary>Class diagram</summary>

Classes are `model` declarations, attributes are fields, and associations are field types.

```mermaid
classDiagram
  class Order {
    string id
    string userId
    OrderLine[] lines
    datetime placedAt
  }
  class OrderLine {
    string item
    int quantity
  }
  Order --> "*" OrderLine : lines
```

```
model Order {
  id: string;
  userId: string;
  lines: OrderLine[];
  placedAt: datetime;
}

model OrderLine {
  item: string;
  quantity: int;
}
```

**What you get**: Models compile directly into target-language data types.

</details>

*The diagrams above are hand-drawn for this README; in Hozo's IDE they will be rendered directly from the specification.*

## From Hozo to Code and Test Harness

Open any item below to see Hozo input alongside generated output (shown in Go, the initial target language, with boilerplate omitted).

### Flow and Implementation Slots

<details>
<summary>Wiring → function body</summary>

Call order and branching are generated verbatim, using the classification definition (here, type-based) to determine branches.

```
classify Credential of Token? {
  Presented: Token? as Token;
  Absent:    Token? as else;
}

export fn authenticate(token: Token?): Session {
  return match (token by Credential) {
    Presented => sessionOf(token);
    Absent    => throw Unauthorized;
  }
}
```

```go
func (o *ops) Authenticate(ctx context.Context, token *Token) (Session, error) {
	if token != nil {
		return o.SessionOf(ctx, *token)
	}
	return Session{}, Unauthorized{}
}
```

</details>

<details>
<summary>Bodyless function (leaf) → interface slot</summary>

Each function whose body is written by a human or AI becomes an interface method. Passing an incomplete implementation to `New` fails to compile.

```
fn sessionOf(token: Token): Session;
```

```go
type Leaves interface {
	SessionOf(ctx context.Context, token Token) (Session, error)
}

func New(leaves Leaves) Ops
```

</details>

### Data and Validation

<details>
<summary>Model and constraints → type and Validate method</summary>

Models generate data types, while `@valid.*` decorators generate validation logic reporting each violated field path.

```
model OrderLine {
  item: string;
  @valid.min(1) quantity: int;
}
```

```go
type OrderLine struct {
	Item     string `json:"item"`
	Quantity int64  `json:"quantity"`
}

func (m OrderLine) Validate() error {
	var violations []runtime.Violation
	if int64(m.Quantity) < 1 {
		violations = append(violations, runtime.Violation{Path: "quantity", Constraint: "min"})
	}
	if len(violations) == 0 {
		return nil
	}
	return &runtime.ValidationError{Violations: violations}
}
```

</details>

### External Boundaries

<details>
<summary>@http.* → HTTP handler</summary>

Routing, request decoding, and required checks are derived from decorators—leaving the underlying function completely unaware of HTTP.

```
model PlaceOrderInput {
  @http.header("Authorization") token: string?;
  @http.required @http.body lines: OrderLine[];
}

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order;
```

```go
mux.HandleFunc("POST /orders", func(w http.ResponseWriter, r *http.Request) {
	var in PlaceOrderInput
	req := httpRequest{r: r}
	req.header("Authorization", &in.Token)
	req.body("lines", &in.Lines, httpRequired)
	if !req.ok(w) {
		return
	}
	out, err := ops.PlaceOrder(r.Context(), in)
	if err != nil {
		httpWriteError(w, err)
		return
	}
	httpWriteResult(w, out)
})
```

</details>

<details>
<summary>@db.* → table schema and SQL queries</summary>

State becomes a table and effects become SQL statements, keeping the rest of the specification completely SQL-free.

```
model User {
  @db.key    @db.text id: string;
  @db.unique @db.text email: string;
  @db.text name: string;
}

@db.table
state users: list<User>;

@db.insert
effect fn createUser(user: User): effects users.post;
```

```go
const Schema = `CREATE TABLE IF NOT EXISTS "users" (
  "id" TEXT NOT NULL PRIMARY KEY,
  "email" TEXT NOT NULL UNIQUE,
  "name" TEXT NOT NULL
);
`

func (t UsersTable) CreateUser(ctx context.Context, user User) error {
	args, err := dbArgsUser(user)
	if err != nil {
		return err
	}
	return dbExec(ctx, t.db,
		`INSERT INTO "users" ("id", "email", "name") VALUES (?1, ?2, ?3)`, args...)
}
```

</details>

### Test Harness (Three-Stage Guarantee)

Hozo verifies required test coverage across three distinct stages:

1. **Compilation**: Missing test cases fail to compile against generated interfaces/traits.
2. **Coverage verification (`hozoc coverage-analyze`)**: Cross-checks generated test maps against runtime coverage profiles to ensure every required test actually executed.
3. **Execution**: Verifies that every executed test passes.

<details>
<summary>Bodyless function → required unit test interface</summary>

Every leaf function requires corresponding unit test cases; omitting any case causes a compile error at `RunLeaves`.

```
fn sessionOf(token: Token): Session;
```

```go
type SessionOfCases interface {
	OK() SessionOfCase
}

type SessionOfCase struct {
	Token auth.Token
	Then  func(t *testing.T, got auth.Session, err error)
}

type LeafCases interface {
	SessionOf() SessionOfCases
}

func RunLeaves(t *testing.T, leaves auth.Leaves, c LeafCases)
```

</details>

<details>
<summary>Entry point → auto-generated integration tests per exception source</summary>

You supply only the base interface cases (such as `OK` and `BadRequest`). For every exception reachable from the entry point, Hozo generates an integration test that injects the exception at its exact origin and asserts the HTTP status and response shape.

```
@http.status(401)
exception Unauthorized;

@http.status(409)
exception OutOfStock;

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order {
  val session = authenticate(in.token);
  return reserve(session, in.lines);
}

fn authenticate(token: string?): Session
  throws Unauthorized;

fn reserve(session: Session, lines: OrderLine[]): Order
  throws OutOfStock;
```

```go
type PlaceOrderHTTPCases interface {
	OK() PlaceOrderHTTPCase
	BadRequest() PlaceOrderHTTPCase
}

t.Run("Unauthorized", func(t *testing.T) {
	t.Run("api.authenticate", func(t *testing.T) {
		k := cases.OK()
		res, _ := send(t, k, func(f *Fakes) {
			f.Leaves.Authenticate.Throws(api.Unauthorized{})
		})
		httpWantThrown[api.Unauthorized](t, res, 401)
	})
})
t.Run("OutOfStock", func(t *testing.T) {
	t.Run("api.reserve", func(t *testing.T) {
		k := cases.OK()
		res, _ := send(t, k, func(f *Fakes) {
			f.Leaves.Reserve.Throws(api.OutOfStock{})
		})
		httpWantThrown[api.OutOfStock](t, res, 409)
	})
})
```

</details>

## Architectural Highlights

- **Language- and vocabulary-agnostic core**: `hozoc` knows neither target languages nor domain vocabularies. Code generation is delegated through a language-neutral IR to **WASM-sandboxed plugins** split into language bases and vocabulary add-ons.
- **Two plugin principles**: *Do not infer output* (decorators wrap behavior rather than guessing intent from types) and *do not inspect function internals* (every function gets a uniform, idiomatic signature for its target language).
- **Model-first**: Namespaces without code-generation targets and non-generating annotation decorators are first-class citizens, allowing human actions and external systems to be modeled and checked in the same specification.

## Status

Hozo is unreleased at version 0.x, with no compatibility guarantees between versions yet.

- **Exists**:
  - Current compiler `hozoc` (Go implementation in `main/cmd/hozoc-old`), coverage verification (`hozoc tests`), and language server (`hozoc lsp`).
  - WASM plugin ecosystem:
    - **Go**: base `go`, plus `go-valid`, `go-sqlite`, `go-http`, `go-cli`, and `go-design`.
    - **Rust**: base `rust`, plus `rust-valid`, `rust-cli`, `rust-design`, and the `hozo-runtime` crate.
    - **Vocabularies**: `language`, `valid`, `db`, `http`, `cli`, `design`, `browser`, `fs`, `ui`, and `l10n`.
  - **In progress**: Rewriting `hozoc` in Rust (`cli/` plus `apps/common`, `apps/config`, `apps/analyzer`, and `apps/lint`—each `apps/*` crate compiles standalone to `wasm32-unknown-unknown`).
- **Does not exist yet**:
  - Web IDE for drawing, reviewing, and writing edits back to `.hozo` (being designed under `web/ide/`).
  - MCP server for AI agents (`apps/mcp/` planned).
  - Target language plugins beyond Go and Rust (such as TypeScript).
  - Auto-generated tests for row-level state transitions.
  - A license.

## Documentation

Public-facing documentation pages will be prepared by the v1 release. Repository conventions and the map of internal specifications start at [CONTRIBUTING.md](CONTRIBUTING.md) (in Japanese).
