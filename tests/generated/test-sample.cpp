// The generated client's rules, on tests/specs/sample.toml (`sample`) and an edited copy (`variant`), through the
// library's `BlockingSession` and a scripted transport that records every request.

#include <ahead.hpp>
#include <edge.hpp>
#include <edsign.hpp>
#include <forms.hpp>
#include <jwt.hpp>
#include <omitted.hpp>
#include <sample.hpp>
#include <sideless.hpp>
#include <strict.hpp>
#include <variant.hpp>
#include <words.hpp>

#include <algotradelib/runner>

#include <catch2/catch_test_macros.hpp>

#include <deque>

namespace {

namespace atl = algotradelib;
namespace http = boost::beast::http;
using atl::runner::SendOutcome;

using Header = std::pair<std::string, std::string>;

atl::network::HttpResponse reply(int status, std::string body, std::vector<Header> headers = {}) {
  atl::network::HttpResponse out;
  out.result(static_cast<unsigned>(status));
  for (const auto& [name, value] : headers) {
    out.set(name, value);
  }
  out.body() = std::move(body);
  return out;
}

std::chrono::system_clock::time_point noon() {
  return std::chrono::system_clock::time_point{} + std::chrono::seconds(1772467200);
}

// Replies in order, a throw for an empty one; token requests get `token_` and are kept apart.
struct Script {
  std::deque<std::optional<atl::network::HttpResponse>> replies_;
  std::vector<sample::engine::Request> sent_;
  int tokens_{0};
  std::chrono::system_clock::time_point now_ = noon();
  atl::network::HttpResponse token_ = reply(200, R"({"access_token":"T","expires_in":3600})");

  template <class Request>
  atl::network::HttpResponse answer(const Request& request) {
    if (request.target_ == "/oauth/token") {
      ++tokens_;
      return token_;
    }
    sent_.push_back(
      sample::engine::Request{request.origin_, request.method_, request.target_, request.body_, request.headers_}
    );
    REQUIRE(!replies_.empty());
    auto next = std::move(replies_.front());
    replies_.pop_front();
    if (!next) {
      throw std::runtime_error("connection reset");
    }
    return *next;
  }

  void add(int status, std::string body, std::vector<Header> headers = {}) {
    replies_.emplace_back(reply(status, std::move(body), std::move(headers)));
  }

  void lose() {
    replies_.emplace_back(std::nullopt);
  }
};

template <class Config>
Config config() {
  Config out;
  out.env_ = "real";
  out.login_.key_ = "K";
  out.login_.secret_ = "S";
  out.login_.account_number_ = "ACC";
  out.options_.account_ = "A1";
  return out;
}

// A client through the library's `BlockingSession`, as a run calls it.
template <class Client>
struct Broker {
  atl::BlockingSession<Client> session_;

  auto place(const atl::OrderRequest& order) {
    return session_.place(order);
  }

  auto cancel(const std::string& reference) {
    atl::OrderRef<typename atl::BrokerTraits<Client>::BrokerTag> ref;
    ref.primary_ = reference;
    atl::AmendInstruction all;
    all.all_remaining_ = true;
    return session_.cancel(ref, all);
  }

  auto quote(const atl::InstrumentId& id) {
    return session_.quote(id);
  }

  auto holdings() {
    return session_.holdings();
  }

  auto instrument(const atl::InstrumentId& id) {
    return session_.instrument(id);
  }

  auto buying_power(const atl::Currency& currency) {
    return session_.buying_power(currency);
  }

  auto bars(const atl::BarQuery& query) {
    return session_.bars(query);
  }

  auto working_orders() {
    return session_.working_orders();
  }

  auto order_history(const atl::Date& from, const atl::Date& to) {
    atl::OrderHistoryQuery query;
    query.from_ = from;
    query.to_ = to;
    return session_.order_history(query);
  }
};

template <class Namespace>
auto connect(
  const std::shared_ptr<Script>& script, typename Namespace::Config settings = config<typename Namespace::Config>()
) {
  using Client = typename Namespace::Client;
  typename Namespace::Operations operations(
    std::move(settings),
    [script](const typename Namespace::Request& request) {
      return script->answer(request);
    },
    [script] {
      return script->now_;
    }
  );
  return std::make_shared<Broker<Client>>(
    Broker<Client>{atl::BlockingSession<Client>(std::make_shared<Client>(std::move(operations), noon), {})}
  );
}

struct Sample {
  using Client = sample::Client;
  using Operations = sample::Operations;
  using Config = sample::Config;
  using Request = sample::engine::Request;
};

struct Variant {
  using Client = variant::Client;
  using Operations = variant::Operations;
  using Config = variant::Config;
  using Request = variant::engine::Request;
};

struct Edge {
  using Client = edge::Client;
  using Operations = edge::Operations;
  using Config = edge::Config;
  using Request = edge::engine::Request;
};

struct Omitted {
  using Client = omitted::Client;
  using Operations = omitted::Operations;
  using Config = omitted::Config;
  using Request = omitted::engine::Request;
};

struct Sideless {
  using Client = sideless::Client;
  using Operations = sideless::Operations;
  using Config = sideless::Config;
  using Request = sideless::engine::Request;
};

struct Forms {
  using Client = forms::Client;
  using Operations = forms::Operations;
  using Config = forms::Config;
  using Request = forms::engine::Request;
};

auto forms_client(const std::shared_ptr<Script>& script) {
  forms::Config settings;
  settings.env_ = "real";
  settings.login_.key_ = "K";
  return connect<Forms>(script, settings);
}

atl::InstrumentId us(std::string symbol) {
  return atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, std::move(symbol)};
}

auto sample_client(const std::shared_ptr<Script>& script) {
  return connect<Sample>(script);
}

auto variant_client(const std::shared_ptr<Script>& script) {
  return connect<Variant>(script);
}

atl::OrderRequest order(
  std::string symbol, atl::OrderSide side, atl::OrderType type, std::string quantity, std::optional<std::string> price,
  atl::TimeInForce lasts = atl::TimeInForce::DAY
) {
  atl::OrderRequest out;
  out.instrument_ = atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, std::move(symbol)};
  out.side_ = side;
  out.type_ = type;
  out.time_in_force_ = lasts;
  out.quantity_ = atl::Decimal64::parse(quantity);
  if (price) {
    out.price_ = atl::Decimal64::parse(*price);
  }
  return out;
}

atl::OrderRequest buy() {
  return order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5");
}

const std::string placed = R"({"result":"0","data":{"ord_no":"0001","org_no":"B1"}})";
const std::string too_late = R"({"result":"9","error":{"code":"E2001","message":"too late"},"data":)";

std::string row(std::string ord_no, std::string code, std::string filled = "0") {
  return R"({"ord_no":)" + ord_no + R"(,"org_no":"B1","code":")" + code +
    R"(","side":"BUY","ord_type":"LMT","state":"OPEN","qty":"10","price":"101.5","filled":")" + filled + R"("})";
}

std::string page(const std::vector<std::string>& rows, std::string extra = "") {
  std::string out = R"({"result":"0","data":{)" + extra + R"("rows":[)";
  for (std::size_t index = 0; index < rows.size(); ++index) {
    out += (index == 0 ? "" : ",") + rows[index];
  }
  return out + "]}}";
}

template <class Result>
SendOutcome outcome(const Result& result) {
  REQUIRE(!result);
  return atl::runner::outcome_of(result.error());
}

std::vector<Header> without_auth(std::vector<Header> headers) {
  headers.erase(headers.begin(), headers.begin() + 2);
  return headers;
}

} // namespace

TEST_CASE("exact requests for buy sell and cancel", "[orders]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  script->add(200, R"({"result":"0","data":{"ord_no":"0002","org_no":"B2"}})");
  script->add(200, R"({"result":"0"})");
  script->add(200, R"({"result":"0"})");
  const auto bought = client->place(buy());
  const auto sold = client->place(
    order("MSFT", atl::OrderSide::SELL, atl::OrderType::LIMIT, "5", "99.25", atl::TimeInForce::IMMEDIATE_OR_CANCEL)
  );
  REQUIRE(bought);
  REQUIRE(sold);
  CHECK(bought.value().ack_.order_id_ == "B1:AAPL:0001");
  CHECK(sold.value().ack_.order_id_ == "B2:MSFT:0002");
  REQUIRE(client->cancel("B1:AAPL:0001"));
  REQUIRE(client->cancel("B2:MSFT:0002"));
  REQUIRE(script->sent_.size() == 4);
  CHECK(script->tokens_ == 1);
  const auto& buy_sent = script->sent_[0];
  CHECK(buy_sent.origin_ == "https://api.sample.test");
  CHECK(buy_sent.method_ == http::verb::post);
  CHECK(buy_sent.target_ == "/v1/orders");
  const std::vector<Header> buy_headers{
    {"Authorization", "Bearer T"}, {"X-Account", "A1"}, {"tr_id", "TB01"}, {"Content-Type", "application/json"}
  };
  CHECK(buy_sent.headers_ == buy_headers);
  CHECK(
    buy_sent.body_ ==
    R"({"account":"ACC","code":"AAPL","side":"BUY","ord_type":"LMT","tif":"DAY","qty":"10","price":"101.5","memo":""})"
  );
  const auto& sell_sent = script->sent_[1];
  const std::vector<Header> sell_headers{{"tr_id", "TS01"}, {"Content-Type", "application/json"}};
  CHECK(without_auth(sell_sent.headers_) == sell_headers);
  CHECK(
    sell_sent.body_ ==
    R"({"account":"ACC","code":"MSFT","side":"SELL","ord_type":"LMT","tif":"IOC","qty":"5","price":"99.25","memo":""})"
  );
  for (std::size_t index : {2U, 3U}) {
    CHECK(script->sent_[index].method_ == http::verb::delete_);
    CHECK(script->sent_[index].body_.empty());
    CHECK(without_auth(script->sent_[index].headers_).empty());
  }
  CHECK(script->sent_[2].target_ == "/v1/orders/0001?org_no=B1&code=AAPL&qty=0");
  CHECK(script->sent_[3].target_ == "/v1/orders/0002?org_no=B2&code=MSFT&qty=0");
}

TEST_CASE("a path value with a reserved character is one segment", "[paths]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, R"({"result":"0","data":{"last":"412.5","vol":"100","at":"2026-03-02T14:59:00Z"}})");
  const auto quote = client->quote(atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, "BRK/B"});
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("412.5"));
  REQUIRE(script->sent_.size() == 1);
  CHECK(script->sent_[0].origin_ == "https://data.sample.test");
  CHECK(script->sent_[0].target_ == "/v1/quote/BRK%2FB");
}

TEST_CASE("dot and empty path values are refused before dispatch", "[paths]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  for (const char* symbol : {".", "..", ""}) {
    const auto quote = client->quote(atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, symbol});
    REQUIRE(!quote);
    CHECK(!quote.error().reached_broker_);
  }
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("an explicit empty request value is sent beside an omitted one", "[paths]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "3", std::nullopt)));
  REQUIRE(script->sent_.size() == 1);
  CHECK(
    script->sent_[0].body_ ==
    R"({"account":"ACC","code":"AAPL","side":"BUY","ord_type":"MKT","tif":"DAY","qty":"3","memo":""})"
  );
}

TEST_CASE("a reply lost after the write is unknown and not sent again", "[order replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->lose();
  const auto result = client->place(buy());
  CHECK(outcome(result) == SendOutcome::INDETERMINATE);
  CHECK(result.error().category_ == atl::ErrorCategory::TRANSPORT);
  CHECK(script->sent_.size() == 1);
}

TEST_CASE("a success-shaped non-2xx order reply is unknown", "[order replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(409, placed);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
}

TEST_CASE("an unreadable unlisted order reply is unknown", "[order replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(400, "<html>bad request</html>");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
}

TEST_CASE("a listed status-only refusal is a refusal", "[order replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(403, "");
  const auto result = client->place(buy());
  CHECK(outcome(result) == SendOutcome::REJECTED);
  CHECK(result.error().category_ == atl::ErrorCategory::HTTP);
  CHECK(result.error().http_status_ == 403);
}

TEST_CASE("a well-formed unlisted 4xx order reply is unknown", "[unlisted errors]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(400, R"({"result":"1","error":{"code":"E9999","message":"no"}})");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
}

TEST_CASE("an order reply matching the read path's auth is unknown", "[unlisted errors]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(401, R"({"result":"1","error":{"code":"AUTH","message":"expired"}})");
  script->add(401, R"({"result":"1","error":{"code":"AUTH","message":"expired"}})");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  const auto holdings = client->holdings();
  REQUIRE(!holdings);
  CHECK(holdings.error().category_ == atl::ErrorCategory::AUTHENTICATION);
}

TEST_CASE("a listed order refusal is a refusal", "[unlisted errors]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(400, R"({"result":"1","error":{"code":"E1001","message":"declined"}})");
  CHECK(outcome(client->place(buy())) == SendOutcome::REJECTED);
}

TEST_CASE("typed empty acknowledgements do not block a refusal", "[acknowledgements]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  for (const char* data : {R"({"qty":""})", R"({"qty":"000"})", R"({"qty":0})", R"({"qty":0.0})", R"({})"}) {
    script->add(200, too_late + data + "}");
    const auto result = client->cancel("B1:AAPL:0001");
    CHECK(outcome(result) == SendOutcome::REJECTED);
  }
}

TEST_CASE("a wrong-typed acknowledgement field blocks a refusal", "[acknowledgements]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  for (const char* data : {R"({"qty":true})", R"({"qty":null})", R"({"qty":[]})", R"({"qty":"5"})", R"({"qty":5})"}) {
    script->add(200, too_late + data + "}");
    CHECK(outcome(client->cancel("B1:AAPL:0001")) == SendOutcome::INDETERMINATE);
  }
}

TEST_CASE("an acknowledgement path that leaves the reply fails closed", "[acknowledgements]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  for (const char* data : {R"("x")", R"([{"qty":0}])", "7"}) {
    script->add(200, too_late + data + "}");
    CHECK(outcome(client->cancel("B1:AAPL:0001")) == SendOutcome::INDETERMINATE);
  }
}

TEST_CASE("missing rows make a listing incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, R"({"result":"0","data":{}})");
  const auto listed = client->working_orders();
  REQUIRE(!listed);
  CHECK(listed.error().broker_code_ == "incomplete_listing");
}

TEST_CASE("a continuation without a cursor is incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}), {{"cont-yn", "Y"}});
  const auto listed = client->working_orders();
  REQUIRE(!listed);
  CHECK(listed.error().broker_code_ == "incomplete_listing");
  CHECK(script->sent_.size() == 1);
}

TEST_CASE("an unrecognized page flag is incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}), {{"cont-yn", "X"}, {"next-key", "K1"}});
  const auto listed = client->working_orders();
  REQUIRE(!listed);
  CHECK(listed.error().broker_code_ == "incomplete_listing");
}

TEST_CASE("a terminal flag ends and a continuation flag goes on", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}), {{"cont-yn", "Y"}, {"next-key", "K1"}});
  script->add(200, page({row("2", "MSFT")}), {{"cont-yn", "N"}});
  const auto listed = client->working_orders();
  REQUIRE(listed);
  CHECK(listed.value().orders_.size() == 2);
  REQUIRE(script->sent_.size() == 2);
  CHECK(without_auth(script->sent_[0].headers_).empty());
  const std::vector<Header> next{{"cont-yn", "Y"}, {"next-key", "K1"}};
  CHECK(without_auth(script->sent_[1].headers_) == next);
  CHECK(script->sent_[1].target_ == "/v1/orders?account=ACC&state=open");
}

TEST_CASE("an absent flag ends only with absent last", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}));
  script->add(200, page({}));
  const auto working = client->working_orders();
  REQUIRE(working);
  CHECK(working.value().orders_.size() == 1);
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(!history);
  CHECK(history.error().broker_code_ == "incomplete_listing");
  CHECK(script->sent_[1].target_ == "/v1/orders/history?account=ACC&from=20260302&to=20260302");
}

TEST_CASE("the page cap with a next page offered is incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  for (const char* next : {"c1", "c2", "c3"}) {
    script->add(
      200,
      page({row(next == std::string("c1") ? "1" : "2", "AAPL")}, std::string(R"("more":"Y","next":")") + next + R"(",)")
    );
  }
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(!history);
  CHECK(history.error().broker_code_ == "incomplete_listing");
  REQUIRE(script->sent_.size() == 3);
  CHECK(script->sent_[2].target_ == "/v1/orders/history?account=ACC&from=20260302&to=20260302&cursor=c2");
}

TEST_CASE("a repeated cursor is incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}, R"("more":"Y","next":"c1",)"));
  script->add(200, page({row("2", "AAPL")}, R"("more":"Y","next":"c1",)"));
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(!history);
  CHECK(history.error().broker_code_ == "incomplete_listing");
  CHECK(script->sent_.size() == 2);
}

TEST_CASE("a header-driven listing reads its continuation header through the lookup", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("1", "AAPL")}), {{"Cont-YN", "Y"}, {"Next-Key", "K1"}});
  script->add(200, page({row("2", "MSFT")}), {{"CONT-YN", "N"}});
  const auto listed = client->working_orders();
  REQUIRE(listed);
  CHECK(listed.value().orders_.size() == 2);
}

TEST_CASE("an unmapped order type is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = variant_client(script);
  const auto result = client->place(order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "1", std::nullopt));
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().broker_code_ == "order_unsupported");
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("an unmapped time in force is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  auto lasting = buy();
  lasting.time_in_force_ = atl::TimeInForce::FILL_OR_KILL;
  const auto result = client->place(lasting);
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().broker_code_ == "order_unsupported");
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("an unmapped side is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = variant_client(script);
  const auto result = client->place(order("AAPL", atl::OrderSide::SELL, atl::OrderType::LIMIT, "1", "100"));
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().broker_code_ == "order_unsupported");
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("a token failure before an order is not sent", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->token_ = reply(500, "");
  const auto result = client->place(buy());
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(script->tokens_ == 1);
  CHECK(script->sent_.empty());
}

TEST_CASE("a cancel sends the whole remainder literal after a partial fill", "[cancel]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  script->add(200, page({row(R"("0001")", "AAPL", "4")}));
  script->add(200, R"({"result":"0"})");
  REQUIRE(client->place(buy()));
  const auto listed = client->working_orders();
  REQUIRE(listed);
  REQUIRE(listed.value().orders_.size() == 1);
  CHECK(listed.value().orders_[0].order_.execution_.filled_quantity_ == atl::Decimal64::parse("4"));
  REQUIRE(client->cancel("B1:AAPL:0001"));
  CHECK(script->sent_[2].target_ == "/v1/orders/0001?org_no=B1&code=AAPL&qty=0");
}

TEST_CASE("an incomplete operation returns an incomplete listing", "[incomplete]") {
  auto script = std::make_shared<Script>();
  auto client = variant_client(script);
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(!history);
  CHECK(history.error().broker_code_ == "incomplete_listing");
  CHECK(script->sent_.empty());
}

TEST_CASE("a composed reference round trips", "[references]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  script->add(200, page({row(R"("0001")", "AAPL")}));
  script->add(200, page({row(R"("0001")", "AAPL")}, R"("more":"N",)"));
  script->add(200, R"({"result":"0"})");
  const auto bought = client->place(buy());
  REQUIRE(bought);
  const auto& reference = bought.value().ack_.order_id_;
  const auto working = client->working_orders();
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(working);
  REQUIRE(history);
  REQUIRE(working.value().orders_.size() == 1);
  REQUIRE(history.value().orders_.size() == 1);
  CHECK(working.value().orders_[0].ref_.primary_ == reference);
  CHECK(history.value().orders_[0].order_id_ == reference);
  REQUIRE(client->cancel(reference));
  CHECK(script->sent_[3].target_ == "/v1/orders/0001?org_no=B1&code=AAPL&qty=0");
}

TEST_CASE("one order id with two symbols gives two references", "[references]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row("7", "AAPL"), row("7", "MSFT")}));
  const auto listed = client->working_orders();
  REQUIRE(listed);
  REQUIRE(listed.value().orders_.size() == 2);
  CHECK(listed.value().orders_[0].ref_.primary_ == "B1:AAPL:7");
  CHECK(listed.value().orders_[1].ref_.primary_ == "B1:MSFT:7");
}

TEST_CASE("ids pass through as written", "[references]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, page({row(R"("000123")", "AAPL"), row(R"(" 45 ")", "AAPL")}));
  const auto listed = client->working_orders();
  REQUIRE(listed);
  REQUIRE(listed.value().orders_.size() == 2);
  CHECK(listed.value().orders_[0].ref_.primary_ == "B1:AAPL:000123");
  CHECK(listed.value().orders_[1].ref_.primary_ == "B1:AAPL: 45 ");
}

TEST_CASE("a page flag that is an object or an array is incomplete", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Edge>(script);
  for (const char* flag : {R"("more":{},"next":"c1",)", R"("more":["N"],"next":"c1",)"}) {
    script->add(200, page({}, flag));
    const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
    REQUIRE(!history);
    CHECK(history.error().broker_code_ == "incomplete_listing");
  }
}

TEST_CASE("an acknowledgement field of any refusal vetoes every refusal", "[acknowledgements]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  const auto cancel = [&](int status, const std::string& body) {
    script->add(status, body);
    return outcome(client->cancel("B1:AAPL:0001"));
  };
  CHECK(cancel(404, R"({"result":"1","error":{"code":"E2002"},"data":{"qty":"1"}})") == SendOutcome::INDETERMINATE);
  CHECK(cancel(403, R"({"data":{"qty":"1"}})") == SendOutcome::INDETERMINATE);
  CHECK(cancel(404, R"({"result":"1","error":{"code":"E2002"},"data":{"qty":""}})") == SendOutcome::REJECTED);
  CHECK(cancel(403, "<html>forbidden</html>") == SendOutcome::REJECTED);
}

TEST_CASE("an unreadable order success is unknown", "[order replies]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Edge>(script);
  script->add(200, placed);
  script->add(200, "<html>done</html>");
  REQUIRE(client->place(buy()));
  CHECK(outcome(client->cancel("B1:AAPL:0001")) == SendOutcome::INDETERMINATE);
}

TEST_CASE("a value whose field is left out is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Omitted>(script);
  auto lasting = buy();
  lasting.time_in_force_ = atl::TimeInForce::IMMEDIATE_OR_CANCEL;
  const auto result = client->place(lasting);
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().broker_code_ == "order_unsupported");
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("a failed token renewal leaves no token to reuse", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->token_ = reply(200, R"({"access_token":"T1","expires_in":100})");
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  script->now_ += std::chrono::seconds(50);
  script->token_ = reply(200, R"({"access_token":"T2","expires_in":"soon"})");
  CHECK(outcome(client->place(buy())) == SendOutcome::REFUSED_LOCALLY);
  script->token_ = reply(200, R"({"access_token":"T3","expires_in":3600})");
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_ == 3);
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[1].headers_[0].second == "Bearer T3");
}

TEST_CASE("an order whose only side binding is left out is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Sideless>(script);
  const auto result = client->place(buy());
  CHECK(outcome(result) == SendOutcome::REFUSED_LOCALLY);
  CHECK(result.error().broker_code_ == "order_unsupported");
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("a reply that is not the container the spec reads fails the read", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, R"({"result":"0","data":[{"name":"Apple","lot":"1","tick":"0.01"}]})");
  const auto instrument = client->instrument(atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, "AAPL"});
  REQUIRE(!instrument);
  CHECK(instrument.error().category_ == atl::ErrorCategory::PROTOCOL);
}

TEST_CASE("a carried field replaces the request field of its name", "[listings]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Edge>(script);
  script->add(200, page({row("1", "AAPL")}, R"("more":"Y","next":"c1",)"));
  script->add(200, page({}, R"("more":"N",)"));
  REQUIRE(client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2}));
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[0].target_ == "/v1/orders/history?account=ACC&cursor=&from=20260302&to=20260302");
  CHECK(script->sent_[1].target_ == "/v1/orders/history?account=ACC&cursor=c1&from=20260302&to=20260302");
}

TEST_CASE("buying power in a currency the spec does not price is refused before dispatch", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  const auto result = client->buying_power(atl::Currency("EUR"));
  REQUIRE(!result);
  CHECK(result.error().broker_code_ == "unsupported_currency");
  CHECK(!result.error().reached_broker_);
  CHECK(script->sent_.empty());
  CHECK(script->tokens_ == 0);
}

TEST_CASE("numbers are read from their text", "[replies]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->add(200, R"({"result":"0","data":{"last":1234567.123456789,"vol":1.5E-4,"at":"2026-03-02T14:59:00Z"}})");
  const auto quote = client->quote(atl::InstrumentId{atl::Country::US, atl::Venue::UNSPECIFIED, "AAPL"});
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("1234567.123456789"));
  CHECK(quote.value().volume_ == atl::Decimal64::parse("0.00015"));
}

TEST_CASE("holdings cover the whole holding only where the spec says so", "[holdings]") {
  auto script = std::make_shared<Script>();
  auto stating = sample_client(script);
  auto silent = variant_client(script);
  const std::string rows = R"({"result":"0","data":{"rows":[{"code":"AAPL","qty":"10","sellable":"10","avg":"100"}]}})";
  script->add(200, rows);
  script->add(200, rows);
  const auto stated = stating->holdings();
  const auto unstated = silent->holdings();
  REQUIRE(stated);
  REQUIRE(unstated);
  using Coverage = atl::SellableBasis::Coverage;
  CHECK(stated.value().sellable_basis_.coverage_ == Coverage::WHOLE_HOLDING);
  CHECK(unstated.value().sellable_basis_.coverage_ == Coverage::UNESTABLISHED);
  using Resting = atl::SellableBasis::RestingTreatment;
  CHECK(stated.value().sellable_basis_.resting_ == Resting::DEDUCT);
  CHECK(unstated.value().sellable_basis_.resting_ == Resting::UNESTABLISHED);
}

TEST_CASE("a token is renewed five minutes before it expires", "[before dispatch]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  for (const int after : {0, 3299, 3301}) {
    script->now_ = noon() + std::chrono::seconds(after);
    script->add(200, placed);
    REQUIRE(client->place(buy()));
  }
  CHECK(script->tokens_ == 2);
  script->add(401, "{}");
  script->add(200, placed);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_ == 3);
  CHECK(script->sent_.size() == 5);
}

TEST_CASE("an index step reads a row whose words strip unsign and skip a zero", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-101.5","vol":"0"}]})");
  script->add(200, R"({"data":[{"code":"XMSFT","last":"1","vol":"5"}]})");
  script->add(200, R"({"data":[{"code":5,"last":"1"}]})");
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("101.5"));
  CHECK(!quote.value().volume_);
  CHECK(!client->quote(us("AAPL")));
  CHECK(client->quote(us("AAPL")));
  CHECK(script->sent_[0].target_ == "/quote?code=XAAPL&ts=1772467200000");
}

TEST_CASE("a row pick takes its first row and no row is not listed", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"result":[{"ticker":"MSFT","name":"M"},{"ticker":"AAPL","name":"Apple"},{"ticker":"AAPL"}]})");
  script->add(200, R"({"result":[{"ticker":"MSFT","name":"M"}]})");
  const auto listed = client->instrument(us("AAPL"));
  REQUIRE(listed);
  CHECK(listed.value().name_ == "Apple");
  const auto missing = client->instrument(us("AAPL"));
  REQUIRE(!missing);
  CHECK(missing.error().broker_code_ == "instrument_not_listed");
  CHECK(missing.error().reached_broker_);
}

TEST_CASE("a currency pick takes the last row and no row reads zero", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200, R"({"balances":[{"asset":"USD","free":"1"},{"asset":"EUR","free":"7"},{"asset":"USD","free":"2.5"}]})"
  );
  script->add(200, R"({"balances":[{"asset":"EUR","free":"7"}]})");
  const auto some = client->buying_power(atl::Currency("USD"));
  const auto none = client->buying_power(atl::Currency("USD"));
  REQUIRE(some);
  REQUIRE(none);
  CHECK(some.value().cash_.amount_ == atl::Decimal64::parse("2.5"));
  CHECK(none.value().cash_.amount_ == atl::Decimal64());
}

TEST_CASE("a symbol form adds text and fields of one word add up", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"rows":[{"asset":"BTC","free":"1.5","locked":"2"}]})");
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 1);
  const auto& position = held.value().positions_[0];
  CHECK(position.instrument_.symbol_ == "KRW-BTC");
  CHECK(position.quantity_ == atl::Decimal64::parse("3.5"));
  CHECK(position.sellable_quantity_ == atl::Decimal64::parse("1.5"));
}

TEST_CASE("a pair code carries the time in force and an omitted word sends no field", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  script->add(200, R"({"id":"2"})");
  REQUIRE(client->place(buy()));
  REQUIRE(client->place(
    order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5", atl::TimeInForce::IMMEDIATE_OR_CANCEL)
  ));
  const auto kill = client->place(
    order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, "10", "101.5", atl::TimeInForce::FILL_OR_KILL)
  );
  CHECK(outcome(kill) == SendOutcome::REFUSED_LOCALLY);
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[0].body_ == R"({"code":"AAPL","side":"B","ord":"00","qty":"10","price":"101.5"})");
  CHECK(script->sent_[1].body_ == R"({"code":"AAPL","side":"B","ord":"11","tif":"IOC","qty":"10","price":"101.5"})");
}

TEST_CASE("a label holds its code and a shared code reads unknown", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"rows":[{"id":"1","code":"AAPL","lbl":"+BUY","ord":"11","tif":"X","qty":"1","at":1772409600000},)"
    R"({"id":"2","code":"AAPL","lbl":"SELL now","ord":"01","tif":"G","qty":"1","at":1772413200000}]})"
  );
  script->add(200, R"({"rows":[]})");
  const auto history = client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2});
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 2);
  const auto& first = history.value().orders_[0];
  const auto& second = history.value().orders_[1];
  CHECK(first.side_ == atl::OrderSide::BUY);
  CHECK(first.type_ == atl::OrderType::LIMIT);
  CHECK(first.time_in_force_ == atl::TimeInForce::IMMEDIATE_OR_CANCEL);
  CHECK(second.side_ == atl::OrderSide::SELL);
  CHECK(second.type_ == atl::OrderType::MARKET);
  CHECK(second.time_in_force_ == atl::TimeInForce::UNKNOWN);
  CHECK(script->sent_[1].target_.find("&until=1772413200000") != std::string::npos);
}

TEST_CASE("a value by order type is sent for that type and an unspecified venue for none", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  REQUIRE(client->place(
    order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "3", std::nullopt, atl::TimeInForce::IMMEDIATE_OR_CANCEL)
  ));
  REQUIRE(script->sent_.size() == 1);
  CHECK(script->sent_[0].body_ == R"({"code":"AAPL","side":"B","ord":"02","qty":"3"})");
}

TEST_CASE("a count is what is still wanted with its offset and cap and a bound falls back to now", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  const auto bar = [](std::string t) {
    return R"({"t":)" + t + R"(,"o":"1","h":"2","l":"1","c":"2","v":"9"})";
  };
  script->add(200, R"({"rows":[)" + bar("1772460060000") + "," + bar("1772460000000") + "]}");
  script->add(200, R"({"rows":[)" + bar("1772459940000") + "]}");
  atl::BarQuery query;
  query.instrument_ = us("AAPL");
  query.interval_ = atl::BarInterval::ONE_MINUTE;
  query.count_ = 3;
  query.page_through_ = true;
  const auto series = client->bars(query);
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 3);
  REQUIRE(script->sent_.size() == 2);
  const std::string bound = "&to=2026-03-02T15%3A59%3A59Z&day=20251122";
  CHECK(script->sent_[0].target_ == "/bars?code=AAPL&count=3" + bound);
  CHECK(script->sent_[1].target_ == "/bars?code=AAPL&count=2" + bound + "&until=1772460000000");
}

TEST_CASE("a date range is sent as the market's instants and a list repeats its key", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"rows":[]})");
  script->add(200, R"({"rows":[]})");
  REQUIRE(client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2}));
  REQUIRE(client->order_history(atl::Date{2026, 7, 1}, atl::Date{2026, 7, 2}));
  const std::string states = "&states[]=done&states[]=cancel";
  CHECK(script->sent_[0].target_ == "/history?from=2026-03-02T04%3A59%3A59Z&to=2026-03-03T05%3A00%3A00Z" + states);
  CHECK(script->sent_[1].target_ == "/history?from=2026-07-01T03%3A59%3A59Z&to=2026-07-03T04%3A00%3A00Z" + states);
}

atl::BarQuery bars_of(atl::BarInterval interval, int count) {
  atl::BarQuery query;
  query.instrument_ = us("AAPL");
  query.interval_ = interval;
  query.count_ = count;
  return query;
}

TEST_CASE("a call case replaces the call for an interval a bound today and an environment", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"rows":[{"t":1772323200000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})");
  script->add(200, R"({"rows":[{"t":1772323200000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})");
  auto daily = bars_of(atl::BarInterval::ONE_DAY, 1);
  daily.adjusted_ = true;
  const auto today = client->bars(daily);
  daily.before_ = noon() - std::chrono::hours(72);
  const auto earlier = client->bars(daily);
  REQUIRE(today);
  REQUIRE(earlier);
  CHECK(earlier.value().stamp_ == atl::BarStamp::CLOSE);
  CHECK(!earlier.value().adjusted_);
  CHECK(script->sent_[0].target_.rfind("/today?", 0) == 0);
  CHECK(script->sent_[1].target_.rfind("/daily?", 0) == 0);

  auto demo_script = std::make_shared<Script>();
  forms::Config settings;
  settings.env_ = "demo";
  settings.login_.key_ = "K";
  auto demo = connect<Forms>(demo_script, settings);
  demo_script->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  REQUIRE(demo->quote(us("AAPL")));
  CHECK(demo_script->sent_[0].target_.rfind("/demo/quote?", 0) == 0);
}

TEST_CASE("a bar row may be skipped lack its open or be still forming", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"rows":[{"t":1772467170000,"o":"1","h":"2","l":"1","c":"2","v":"9"},{"t":""},)"
    R"({"t":1772467080000,"o":"1","h":"2","l":"1","c":"2","v":"9","m":"Y"},)"
    R"({"t":1772467020000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})"
  );
  const auto series = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2));
  REQUIRE(series);
  REQUIRE(series.value().bars_.size() == 2);
  CHECK(series.value().bars_[0].open_);
  CHECK(!series.value().bars_[1].open_);
  CHECK(series.value().bars_[1].timestamp_ == noon() - std::chrono::seconds(120));
}

TEST_CASE("bars newest first fail when a row is not older", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(
    200,
    R"({"rows":[{"t":1772460000000,"o":"1","h":"2","l":"1","c":"2","v":"9"},)"
    R"({"t":1772460060000,"o":"1","h":"2","l":"1","c":"2","v":"9"}]})"
  );
  CHECK(!client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2)));
}

TEST_CASE("an order flag is sent as a JSON boolean only when set", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  auto large = buy();
  large.confirm_high_value_ = true;
  REQUIRE(client->place(large));
  CHECK(script->sent_[0].body_.find(R"("confirm":true)") != std::string::npos);
}

TEST_CASE("a cancel succeeds on an empty body where its call says so and needs the words it reads", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(200, R"({"id":"1"})");
  script->add(204, "{}");
  script->add(204, "");
  REQUIRE(client->place(buy()));
  CHECK(!client->cancel("1"));
  CHECK(client->cancel("1"));

  auto demo_script = std::make_shared<Script>();
  forms::Config settings;
  settings.env_ = "demo";
  settings.login_.key_ = "K";
  auto demo = connect<Forms>(demo_script, settings);
  demo_script->add(200, R"({"id":"1"})");
  demo_script->add(200, R"({"id":""})");
  demo_script->add(200, R"({"id":"1"})");
  REQUIRE(demo->place(buy()));
  const auto blank = demo->cancel("1");
  REQUIRE(!blank);
  CHECK(blank.error().category_ == atl::ErrorCategory::PROTOCOL);
  CHECK(demo->cancel("1"));
}

struct EdSign {
  using Client = edsign::Client;
  using Operations = edsign::Operations;
  using Config = edsign::Config;
  using Request = edsign::engine::Request;
};

struct Ahead {
  using Client = ahead::Client;
  using Operations = ahead::Operations;
  using Config = ahead::Config;
  using Request = ahead::engine::Request;
};

struct Words {
  using Client = words::Client;
  using Operations = words::Operations;
  using Config = words::Config;
  using Request = words::engine::Request;
};

struct Strict {
  using Client = strict::Client;
  using Operations = strict::Operations;
  using Config = strict::Config;
  using Request = strict::engine::Request;
};

struct Jwt {
  using Client = jwt::Client;
  using Operations = jwt::Operations;
  using Config = jwt::Config;
  using Request = jwt::engine::Request;
};

template <class Broker>
auto signed_client(const std::shared_ptr<Script>& script, std::string secret) {
  typename Broker::Config settings;
  settings.env_ = "real";
  settings.login_.key_ = "K";
  settings.login_.secret_ = std::move(secret);
  return connect<Broker>(script, settings);
}

std::string unbase64(std::string text, bool url = false) {
  if (url) {
    std::replace(text.begin(), text.end(), '-', '+');
    std::replace(text.begin(), text.end(), '_', '/');
    text.append((4 - text.size() % 4) % 4, '=');
  }
  std::string out(text.size(), '\0');
  const auto count = EVP_DecodeBlock(
    reinterpret_cast<unsigned char*>(out.data()), reinterpret_cast<const unsigned char*>(text.data()),
    static_cast<int>(text.size())
  );
  out.resize(static_cast<std::size_t>(count) - static_cast<std::size_t>(std::count(text.end() - 2, text.end(), '=')));
  return out;
}

std::string unpercent(const std::string& text) {
  std::string out;
  for (std::size_t at = 0; at < text.size(); ++at) {
    if (text[at] == '%') {
      out += static_cast<char>(std::stoi(text.substr(at + 1, 2), nullptr, 16));
      at += 2;
    } else {
      out += text[at];
    }
  }
  return out;
}

TEST_CASE("an ed25519 signature covers the query sent and a bad key sends nothing", "[forms]") {
  std::unique_ptr<EVP_PKEY, decltype(&EVP_PKEY_free)> key(
    EVP_PKEY_Q_keygen(nullptr, nullptr, "ED25519"), &EVP_PKEY_free
  );
  std::unique_ptr<BIO, decltype(&BIO_free)> bio(BIO_new(BIO_s_mem()), &BIO_free);
  REQUIRE(PEM_write_bio_PrivateKey(bio.get(), key.get(), nullptr, nullptr, 0, nullptr, nullptr) == 1);
  char* data = nullptr;
  const auto size = BIO_get_mem_data(bio.get(), &data);
  auto script = std::make_shared<Script>();
  auto client = signed_client<EdSign>(script, std::string(data, static_cast<std::size_t>(size)));
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  REQUIRE(client->quote(us("AAPL")));
  const auto& target = script->sent_[0].target_;
  const auto at = target.find("&signature=");
  REQUIRE(at != std::string::npos);
  const auto payload = target.substr(target.find('?') + 1, at - target.find('?') - 1);
  CHECK(payload == "code=XAAPL&ts=1772467200000");
  const auto signature = unbase64(unpercent(target.substr(at + 11)));
  std::unique_ptr<EVP_MD_CTX, decltype(&EVP_MD_CTX_free)> context(EVP_MD_CTX_new(), &EVP_MD_CTX_free);
  REQUIRE(EVP_DigestVerifyInit(context.get(), nullptr, nullptr, nullptr, key.get()) == 1);
  CHECK(
    EVP_DigestVerify(
      context.get(), reinterpret_cast<const unsigned char*>(signature.data()), signature.size(),
      reinterpret_cast<const unsigned char*>(payload.data()), payload.size()
    ) == 1
  );

  auto refused = std::make_shared<Script>();
  auto bad = signed_client<EdSign>(refused, "not a key");
  const auto failed = bad->quote(us("AAPL"));
  REQUIRE(!failed);
  CHECK(outcome(failed) == SendOutcome::REFUSED_LOCALLY);
  CHECK(failed.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(failed.error().message_.find("not a key") == std::string::npos);
  CHECK(refused->sent_.empty());
}

TEST_CASE("a jwt carries the access key a fresh nonce and the fields hash and a cancel takes any body", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = signed_client<Jwt>(script, "S3CRET");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1"}]})");
  script->add(200, R"({"rows":[]})");
  script->add(200, R"({"rows":[]})");
  REQUIRE(client->quote(us("AAPL")));
  REQUIRE(client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2}));
  REQUIRE(client->order_history(atl::Date{2026, 3, 2}, atl::Date{2026, 3, 2}));
  const auto bearer = [&](std::size_t index) {
    for (const auto& [name, value] : script->sent_[index].headers_) {
      if (name == "Authorization") {
        return value.substr(7);
      }
    }
    return std::string();
  };
  CHECK(bearer(0).empty());
  const auto token = bearer(1);
  const auto first = token.find('.');
  const auto second = token.rfind('.');
  const auto claims = boost::json::parse(unbase64(token.substr(first + 1, second - first - 1), true)).as_object();
  CHECK(claims.at("access_key").as_string() == "K");
  const std::string fields = "from=2026-03-02T04:59:59Z&to=2026-03-03T05:00:00Z&states[]=done&states[]=cancel";
  unsigned char digest[64];
  unsigned length = 0;
  REQUIRE(EVP_Digest(fields.data(), fields.size(), digest, &length, EVP_sha512(), nullptr) == 1);
  std::string hash;
  for (unsigned index = 0; index < length; ++index) {
    static constexpr char hex[] = "0123456789abcdef";
    hash += std::string(1, hex[digest[index] >> 4]) + hex[digest[index] & 0x0F];
  }
  CHECK(claims.at("query_hash").as_string() == hash);
  unsigned char mac[64];
  std::size_t written = 0;
  const std::string secret = "S3CRET";
  const auto message = token.substr(0, second);
  REQUIRE(
    EVP_Q_mac(
      nullptr, "HMAC", nullptr, "SHA512", nullptr, secret.data(), secret.size(),
      reinterpret_cast<const unsigned char*>(message.data()), message.size(), mac, sizeof mac, &written
    ) != nullptr
  );
  CHECK(unbase64(token.substr(second + 1), true) == std::string(reinterpret_cast<const char*>(mac), written));
  const auto other = bearer(2);
  const auto nonce = [](const std::string& one) {
    const auto dot = one.find('.');
    return boost::json::parse(unbase64(one.substr(dot + 1, one.rfind('.') - dot - 1), true)).as_object().at("nonce");
  };
  CHECK(nonce(token) != nonce(other));

  script->add(200, R"({"id":"1"})");
  script->add(204, "accepted");
  REQUIRE(client->place(buy()));
  CHECK(client->cancel("1"));
}

TEST_CASE(
  "a refusal states its category and an opposing order and a code or a bad body without one leaves it", "[forms]"
) {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(401, "<html>");
  script->add(409, R"({"code":"X"})");
  script->add(400, R"({"code":"U1"})");
  script->add(400, R"({"code":"E1","qty":0})");
  script->add(400, R"({"code":"E1","qty":"00"})");
  const auto login = client->place(buy());
  const auto opposite = client->place(buy());
  const auto unknown_code = client->place(buy());
  const auto acknowledged = client->place(buy());
  const auto declined = client->place(buy());
  REQUIRE(!login);
  CHECK(login.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  CHECK(login.error().http_status_ == 401);
  REQUIRE(!opposite);
  CHECK(opposite.error().opposing_order_pending_);
  CHECK(outcome(unknown_code) == SendOutcome::INDETERMINATE);
  CHECK(outcome(acknowledged) == SendOutcome::INDETERMINATE);
  REQUIRE(!declined);
  CHECK(declined.error().category_ == atl::ErrorCategory::INVALID_ARGUMENT);
  CHECK(outcome(declined) == SendOutcome::REJECTED);

  script->add(401, R"({"code":"L"})");
  script->add(401, R"({"code":"SLOW"})");
  const auto named = client->place(buy());
  REQUIRE(!named);
  CHECK(named.error().category_ == atl::ErrorCategory::AUTHENTICATION);
  const auto slow = client->place(buy());
  REQUIRE(!slow);
  CHECK(slow.error().category_ == atl::ErrorCategory::RATE_LIMIT);
  script->add(409, "<html>");
  const auto unread = client->place(buy());
  REQUIRE(!unread);
  CHECK(unread.error().category_ == atl::ErrorCategory::HTTP);
}

TEST_CASE("a refusal may hold in one environment or by a field's kind and throttling reads before login", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = forms_client(script);
  script->add(400, R"({"code":"E9"})");
  script->add(404, R"({"msg":"404"})");
  script->add(404, R"({"msg":"","data":[]})");
  script->add(404, R"({"msg":1.5})");
  script->add(403, R"({"code":"SLOW"})");
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  CHECK(outcome(client->place(buy())) == SendOutcome::REJECTED);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
  const auto slow = client->quote(us("AAPL"));
  REQUIRE(!slow);
  CHECK(slow.error().category_ == atl::ErrorCategory::RATE_LIMIT);

  auto demo_script = std::make_shared<Script>();
  forms::Config settings;
  settings.env_ = "demo";
  settings.login_.key_ = "K";
  auto demo = connect<Forms>(demo_script, settings);
  demo_script->add(400, R"({"code":"E9"})");
  CHECK(outcome(demo->place(buy())) == SendOutcome::REJECTED);
}

TEST_CASE("a code is cut from the message text", "[forms]") {
  std::unique_ptr<EVP_PKEY, decltype(&EVP_PKEY_free)> key(
    EVP_PKEY_Q_keygen(nullptr, nullptr, "ED25519"), &EVP_PKEY_free
  );
  std::unique_ptr<BIO, decltype(&BIO_free)> bio(BIO_new(BIO_s_mem()), &BIO_free);
  REQUIRE(PEM_write_bio_PrivateKey(bio.get(), key.get(), nullptr, nullptr, 0, nullptr, nullptr) == 1);
  char* data = nullptr;
  const auto size = BIO_get_mem_data(bio.get(), &data);
  auto script = std::make_shared<Script>();
  auto client = signed_client<EdSign>(script, std::string(data, static_cast<std::size_t>(size)));
  script->add(400, R"x({"msg":"[2000](E1:no funds)"})x");
  script->add(400, R"x({"msg":"[2000](E1:no funds"})x");
  const auto declined = client->place(buy());
  REQUIRE(!declined);
  CHECK(declined.error().broker_code_ == "E1");
  CHECK(outcome(declined) == SendOutcome::REJECTED);
  CHECK(outcome(client->place(buy())) == SendOutcome::INDETERMINATE);
}

TEST_CASE("a reply repeats the order sent and a cancel sends the placed quantity", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(200, R"({"id":"A1","code":"AAPL","qty":"10.0","price":101.50})");
  script->add(200, R"({"id":"A2","code":"AAPL","qty":"10","price":"101.5","venue":"X"})");
  script->add(200, R"({"id":"A3","code":"MSFT","qty":"10","price":"101.5"})");
  script->add(200, R"({"id":"A9"})");
  script->add(200, R"({"id":"A1"})");
  REQUIRE(client->place(buy()));
  const auto venue = client->place(buy());
  REQUIRE(!venue);
  CHECK(venue.error().broker_code_ == "mismatched_reply");
  CHECK(outcome(venue) == SendOutcome::INDETERMINATE);
  CHECK(!client->place(buy()));
  CHECK(!client->cancel("A1"));
  CHECK(client->cancel("A1"));
  CHECK(script->sent_.back().target_.find("left=10") != std::string::npos);
}

TEST_CASE("a throttled reply states its wait in a header or by its rule", "[forms]") {
  const auto wait = [](int status, std::string body, std::vector<Header> headers) {
    auto script = std::make_shared<Script>();
    auto client = forms_client(script);
    script->add(status, std::move(body), std::move(headers));
    const auto result = client->quote(us("AAPL"));
    REQUIRE(!result);
    CHECK(result.error().category_ == atl::ErrorCategory::RATE_LIMIT);
    return result.error().retry_after_;
  };
  CHECK(wait(429, "{}", {{"Retry-After", "7"}}) == std::chrono::seconds(7));
  CHECK(wait(403, R"({"code":"SLOW"})", {}) == std::chrono::seconds(2));
  CHECK(!wait(429, "{}", {}));
  auto ordering = std::make_shared<Script>();
  auto orders = forms_client(ordering);
  ordering->add(401, R"({"code":"SLOW"})", {{"Retry-After", "9"}});
  const auto slow = orders->place(buy());
  REQUIRE(!slow);
  CHECK(slow.error().retry_after_ == std::chrono::seconds(9));

  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto now = std::chrono::duration_cast<std::chrono::seconds>(script->now_.time_since_epoch()).count();
  script->add(429, "{}", {{"X-RateLimit-Reset", std::to_string(now + 30)}});
  const auto result = client->quote(us("AAPL"));
  REQUIRE(!result);
  CHECK(result.error().retry_after_ == std::chrono::seconds(30));
}

TEST_CASE("a host with a budget paces its requests", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto start = std::chrono::steady_clock::now();
  for (int index = 0; index < 3; ++index) {
    script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
    REQUIRE(client->quote(us("AAPL")));
  }
  CHECK(std::chrono::steady_clock::now() - start >= std::chrono::milliseconds(90));
}

TEST_CASE("a token's absolute expiry is read first and an expiry may be required", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = connect<Edge>(script);
  const auto now = std::chrono::duration_cast<std::chrono::seconds>(script->now_.time_since_epoch()).count();
  script->token_ =
    reply(200, R"({"access_token":"T","expires_in":3600,"expires_at":)" + std::to_string(now + 120) + "}");
  script->add(200, placed);
  script->add(200, placed);
  REQUIRE(client->place(buy()));
  REQUIRE(client->place(buy()));
  CHECK(script->tokens_ == 2);
  script->now_ += std::chrono::hours(1);
  script->token_ = reply(200, R"({"access_token":"T"})");
  const auto refused = client->place(buy());
  REQUIRE(!refused);
  CHECK(outcome(refused) == SendOutcome::REFUSED_LOCALLY);
  CHECK(refused.error().category_ == atl::ErrorCategory::AUTHENTICATION);
}

TEST_CASE("number forms stack and a word may be optional or required", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-0","cur":"USD"}]})");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"-101.5","cur":"USD"}]})");
  const auto zero = client->quote(us("AAPL"));
  CHECK(!zero);
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().last_price_ == atl::Decimal64::parse("101.5"));
  const auto at =
    std::chrono::duration_cast<std::chrono::milliseconds>((script->now_ - std::chrono::minutes(10)).time_since_epoch())
      .count();
  const auto bar = [&](const char* symbol, const char* open) {
    return std::string(R"({"t":)") + std::to_string(at) + R"(,"s":)" + symbol + open +
      R"("h":"2","l":"1","c":"2","v":"5","cur":"USD"})";
  };
  script->add(200, R"({"rows":[)" + bar(R"("AAPL")", R"(,"o":"-1.5",)") + "]}");
  script->add(200, R"({"rows":[)" + bar(R"("AAPL")", ",") + "]}");
  script->add(200, R"({"rows":[)" + bar("null", R"(,"o":"1",)") + "]}");
  const auto signed_open = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 1));
  REQUIRE(signed_open);
  REQUIRE(signed_open.value().bars_.size() == 1);
  CHECK(signed_open.value().bars_[0].open_ == atl::Decimal64::parse("1.5"));
  const auto no_open = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 1));
  REQUIRE(no_open);
  CHECK(!no_open.value().bars_[0].open_);
  CHECK(!client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 1)));
}

TEST_CASE("a quote and a series read their currency and buying power is priced in the listed ones", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"KRW"}]})");
  const auto quote = client->quote(us("AAPL"));
  REQUIRE(quote);
  CHECK(quote.value().currency_ == atl::Currency::krw());
  const auto at = std::chrono::duration_cast<std::chrono::milliseconds>(script->now_.time_since_epoch()).count();
  const auto row = [&](int minutes, const char* currency) {
    return R"({"t":)" + std::to_string(at - minutes * 60000) +
      R"(,"s":"AAPL","o":"1","h":"2","l":"1","c":"2","v":"5","cur":")" + currency + R"("})";
  };
  script->add(200, R"({"rows":[)" + row(10, "KRW") + "," + row(11, "KRW") + "]}");
  script->add(200, R"({"rows":[)" + row(10, "KRW") + "," + row(11, "USD") + "]}");
  const auto series = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2));
  REQUIRE(series);
  CHECK(series.value().currency_ == atl::Currency::krw());
  CHECK(!client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2)));
  script->add(200, R"({"balances":[{"asset":"KRW","free":"5"}]})");
  const auto won = client->buying_power(atl::Currency::krw());
  REQUIRE(won);
  CHECK(won.value().cash_.currency_ == atl::Currency::krw());
  const auto euro = client->buying_power(atl::Currency("EUR"));
  REQUIRE(!euro);
  CHECK(euro.error().broker_code_ == "unsupported_currency");
  CHECK(script->sent_.size() == 4);
}

TEST_CASE("listing rows are skipped or kept unique and may be absent and a day dates a time", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(200, R"({"rows":[{"asset":"KRW","free":"1"},{"asset":"AAPL","free":"2","locked":"1"}]})");
  script->add(200, R"({"rows":[{"asset":"AAPL","free":"2"},{"asset":"AAPL","free":"1"}]})");
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 1);
  CHECK(held.value().positions_[0].quantity_ == atl::Decimal64::parse("3"));
  CHECK(!client->holdings());

  const std::string order = R"("code":"AAPL","lbl":"BUY","ord":"00","tif":"G","hm":"093000")";
  script->add(
    200,
    R"({"rows":[{"id":"1",)" + order + R"(,"qty":"5","st":"done"},{"id":"2",)" + order +
      R"(,"qty":"5","st":"wait"},{"id":"3",)" + order + R"(,"done":"4","st":"done"}]})"
  );
  script->add(200, "{}");
  const auto day = atl::Date{2026, 3, 2};
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 2);
  CHECK(history.value().orders_[1].quantity_ == atl::Decimal64::parse("4"));
  CHECK(!history.value().orders_[0].ordered_date_assumed_);
  CHECK(
    history.value().orders_[0].ordered_at_ == std::chrono::system_clock::time_point(std::chrono::seconds(1772461800))
  );
  const auto none = client->order_history(day, day);
  REQUIRE(none);
  CHECK(none.value().orders_.empty());
  const auto sent = script->sent_.size();
  const auto wide = client->order_history(day, atl::Date{2026, 3, 3});
  REQUIRE(!wide);
  CHECK(outcome(wide) == SendOutcome::REFUSED_LOCALLY);
  CHECK(script->sent_.size() == sent);
}

TEST_CASE("a listed order's status comes from the first rule that holds", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto row = [](const char* id, const char* extra) {
    return std::string(R"({"id":")") + id +
      R"(","code":"AAPL","lbl":"BUY","ord":"00","tif":"G","qty":"5","st":"done")" + extra + "}";
  };
  script->add(
    200,
    R"({"rows":[)" + row("1", R"(,"cx":"X")") + "," + row("2", R"(,"cx":"C","done":"5","left":"0")") + "," +
      row("3", R"(,"cx":"N","done":"5","left":"0")") + "," + row("4", R"(,"done":"2","left":"3")") + "," +
      row("5", "") + "]}"
  );
  const auto day = atl::Date{2026, 3, 2};
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 5);
  using Status = atl::OrderStatus;
  CHECK(history.value().orders_[0].status_ == Status::CANCEL_REJECTED);
  CHECK(history.value().orders_[1].status_ == Status::CANCELED);
  CHECK(history.value().orders_[2].status_ == Status::FILLED);
  CHECK(history.value().orders_[3].status_ == Status::PARTIAL_FILLED);
  CHECK(history.value().orders_[4].status_ == Status::PENDING);
}

TEST_CASE("bars go back from the oldest row only when asked and keep the newest", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto at = std::chrono::duration_cast<std::chrono::milliseconds>(script->now_.time_since_epoch()).count();
  const auto rows = [&](std::initializer_list<int> minutes) {
    std::string out = R"({"rows":[)";
    for (const int minute : minutes) {
      out += (out.back() == '[' ? "" : ",") + std::string(R"({"t":)") + std::to_string(at - minute * 60000) +
        R"(,"s":"AAPL","o":"1","h":"2","l":"1","c":"2","v":"5","cur":"USD"})";
    }
    return out + "]}";
  };
  script->add(200, rows({13, 12, 11}));
  const auto one = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2));
  REQUIRE(one);
  REQUIRE(one.value().bars_.size() == 2);
  CHECK(one.value().bars_[0].timestamp_ == script->now_ - std::chrono::minutes(12));
  CHECK(script->sent_.size() == 1);

  script->add(200, rows({13, 12, 11}));
  script->add(200, rows({15, 14}));
  auto query = bars_of(atl::BarInterval::ONE_MINUTE, 4);
  query.page_through_ = true;
  const auto paged = client->bars(query);
  REQUIRE(paged);
  REQUIRE(paged.value().bars_.size() == 4);
  CHECK(paged.value().bars_[0].timestamp_ == script->now_ - std::chrono::minutes(14));
  REQUIRE(script->sent_.size() == 3);
  CHECK(script->sent_[2].target_.find("to=2026-03-02T15%3A46%3A58Z") != std::string::npos);

  CHECK(outcome(client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 6))) == SendOutcome::REFUSED_LOCALLY);
  CHECK(script->sent_.size() == 3);
}

TEST_CASE("pages count up to a short page or end on another flag", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto listed_row = [](const char* id) {
    return std::string(R"({"id":")") + id +
      R"(","code":"AAPL","lbl":"BUY","ord":"00","tif":"G","qty":"5","st":"done"})";
  };
  std::string full;
  for (const char* id : {"1", "2", "3", "4", "5", "6"}) {
    full += (full.empty() ? "" : ",") + listed_row(id);
  }
  script->add(200, R"({"rows":[)" + full + "]}");
  script->add(200, R"({"rows":[)" + listed_row("7") + "]}");
  const auto day = atl::Date{2026, 3, 2};
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  CHECK(history.value().orders_.size() == 7);
  REQUIRE(script->sent_.size() == 2);
  CHECK(script->sent_[1].target_.find("page=2") != std::string::npos);

  auto other = std::make_shared<Script>();
  auto omitted = connect<Omitted>(other);
  other->add(200, page({row("1", "AAPL")}), {{"cont-yn", "X"}});
  const auto listed = omitted->working_orders();
  REQUIRE(listed);
  CHECK(listed.value().orders_.size() == 1);
}

TEST_CASE("a partial series ends at a repeated cursor and returns it", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = signed_client<Jwt>(script, "S3CRET");
  const auto at = std::chrono::duration_cast<std::chrono::milliseconds>(script->now_.time_since_epoch()).count();
  const auto bar = [&](int minute) {
    return R"({"t":)" + std::to_string(at - minute * 60000) + R"(,"o":"1","h":"2","l":"1","c":"2","v":"5"})";
  };
  script->add(200, R"({"next":"c1","rows":[)" + bar(11) + "," + bar(12) + "]}");
  script->add(200, R"({"next":"c1","rows":[)" + bar(13) + "," + bar(14) + "]}");
  script->add(200, R"({"next":"c9","rows":[)" + bar(11) + "," + bar(12) + "]}");
  const auto series = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 9));
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 4);
  CHECK(series.value().next_cursor_ == std::optional<std::string>("c1"));
  CHECK(script->sent_.size() == 2);
  const auto met = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 2));
  REQUIRE(met);
  CHECK(met.value().next_cursor_ == std::optional<std::string>("c9"));
}

TEST_CASE("bars going back stop at the day asked", "[forms]") {
  std::unique_ptr<EVP_PKEY, decltype(&EVP_PKEY_free)> key(
    EVP_PKEY_Q_keygen(nullptr, nullptr, "ED25519"), &EVP_PKEY_free
  );
  std::unique_ptr<BIO, decltype(&BIO_free)> bio(BIO_new(BIO_s_mem()), &BIO_free);
  REQUIRE(PEM_write_bio_PrivateKey(bio.get(), key.get(), nullptr, nullptr, 0, nullptr, nullptr) == 1);
  char* data = nullptr;
  const auto size = BIO_get_mem_data(bio.get(), &data);
  auto script = std::make_shared<Script>();
  auto client = signed_client<EdSign>(script, std::string(data, static_cast<std::size_t>(size)));
  script->add(
    200,
    R"({"rows":[{"t":1772427660000,"o":"1","h":"2","l":"1","c":"2","v":"5"},)"
    R"({"t":1772427600000,"o":"1","h":"2","l":"1","c":"2","v":"5"}]})"
  );
  const auto series = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 5));
  REQUIRE(series);
  CHECK(series.value().bars_.size() == 2);
  CHECK(script->sent_.size() == 1);
}

TEST_CASE("an instrument of another country venue or shape is refused and rows keep their symbol's shape", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  const auto refused = [&](atl::InstrumentId id) {
    const auto quote = client->quote(id);
    return !quote && outcome(quote) == SendOutcome::REFUSED_LOCALLY;
  };
  CHECK(refused(atl::InstrumentId{atl::Country::KR, atl::Venue::UNSPECIFIED, "AAPL"}));
  CHECK(refused(atl::InstrumentId{atl::Country::US, atl::Venue::KRX, "AAPL"}));
  CHECK(refused(us("BRK.B")));
  CHECK(refused(us("ABCDEFGHI")));
  CHECK(script->sent_.empty());
  script->add(200, R"({"rows":[{"asset":"aapl","free":"1"},{"asset":"MSFT","free":"2"}]})");
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 1);
  CHECK(held.value().positions_[0].instrument_.symbol_ == "KRW-MSFT");
  script->add(200, R"({"result":[{"ticker":"AAPL","name":"Apple"}]})");
  const auto listed = client->instrument(us("AAPL"));
  REQUIRE(listed);
  CHECK(listed.value().lot_size_ == atl::Decimal64::parse("1"));
  CHECK(listed.value().price_rule_.bands_.size() == 2);
}

TEST_CASE("an order's quantity price total words and login are checked before sending", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.env_ = "real";
  settings.login_.key_ = "K";
  settings.login_.pin_ = "12a4";
  auto client = connect<Strict>(script, settings);
  const auto refused = [&](const atl::OrderRequest& placed) {
    const auto result = client->place(placed);
    return !result && outcome(result) == SendOutcome::REFUSED_LOCALLY;
  };
  const auto limit = [](std::string quantity, std::string price) {
    return order("AAPL", atl::OrderSide::BUY, atl::OrderType::LIMIT, std::move(quantity), std::move(price));
  };
  CHECK(refused(limit("10", "101.5")));
  settings.login_.pin_ = "1234";
  client = connect<Strict>(script, settings);
  CHECK(refused(limit("1.5", "101.5")));
  CHECK(refused(limit("0", "101.5")));
  CHECK(refused(limit("10", "101.505")));
  CHECK(refused(limit("10", "0")));
  CHECK(refused(limit("1000", "101.5")));
  CHECK(refused(limit("1", "5")));
  CHECK(refused(order("AAPL", atl::OrderSide::BUY, atl::OrderType::MARKET, "1", std::nullopt)));
  CHECK(refused(order("AAPL", atl::OrderSide::SELL, atl::OrderType::MARKET, "1", "101.5")));
  auto routed = limit("10", "101.5");
  routed.venue_ = atl::Venue::NXT;
  CHECK(refused(routed));
  const auto none = client->bars(bars_of(atl::BarInterval::ONE_MINUTE, 0));
  REQUIRE(!none);
  CHECK(none.error().broker_code_ == "invalid_count");
  CHECK(script->sent_.empty());
  script->add(200, R"({"id":"A1","code":"AAPL","qty":"10","price":"101.5"})");
  REQUIRE(client->place(limit("10", "101.5")));
  CHECK(script->sent_[0].body_.find(R"("pin":"1234")") != std::string::npos);

  auto other = std::make_shared<Script>();
  auto sample = sample_client(other);
  auto away = buy();
  away.venue_ = atl::Venue::KRX;
  const auto result = sample->place(away);
  REQUIRE(!result);
  CHECK(result.error().broker_code_ == "venue_unsupported");
}

TEST_CASE("reads before placing hold or refuse the order unsent", "[forms]") {
  auto script = std::make_shared<Script>();
  ahead::Config settings;
  settings.env_ = "real";
  settings.login_.key_ = "K";
  auto client = connect<Ahead>(script, settings);
  const std::string asset = R"({"symbol":"AAPL","tradable":true,"exchange":"NYSE"})";
  const std::string open = R"({"clocks":[{"market":{"mic":"XNYS"},"phase":"core"}]})";
  script->add(200, asset);
  script->add(200, R"({"side":"long","qty":"10"})");
  script->add(200, open);
  script->add(200, R"({"id":"1"})");
  REQUIRE(client->place(order("AAPL", atl::OrderSide::SELL, atl::OrderType::LIMIT, "10", "101.5")));
  REQUIRE(script->sent_.size() == 4);
  CHECK(script->sent_[0].target_ == "/assets/AAPL");
  CHECK(script->sent_[2].target_ == "/clock?markets=XNYS");
  const auto unsent = [&](const auto& result, const char* code) {
    REQUIRE(!result);
    CHECK(!result.error().reached_broker_);
    CHECK(result.error().broker_code_ == code);
  };
  script->add(404, "{}");
  unsent(client->place(buy()), "instrument_not_listed");
  script->add(200, asset);
  script->add(200, R"({"side":"long","qty":"9"})");
  unsent(client->place(order("AAPL", atl::OrderSide::SELL, atl::OrderType::LIMIT, "10", "101.5")), "position_refused");
  script->add(200, R"({"symbol":"AAPL","tradable":false,"exchange":"NYSE"})");
  unsent(client->place(buy()), "asset_refused");
  script->add(200, asset);
  script->add(200, R"({"clocks":[{"market":{"mic":"XNYS"},"phase":"closed"}]})");
  const auto closed = client->place(buy());
  unsent(closed, "clock_refused");
  CHECK(closed.error().category_ == atl::ErrorCategory::CANCELLED);
  script->add(500, "{}");
  const auto lost = client->place(buy());
  REQUIRE(!lost);
  CHECK(!lost.error().reached_broker_);
  CHECK(script->sent_.size() == 11);
}

TEST_CASE("rows are unique before skip required failed compared and read by their own status field", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(
    200,
    R"({"rows":[{"asset":"MSFT","free":"0"},{"asset":"AAPL","free":"2","unit":"KRW","avg":"5"},)"
    R"({"asset":"IBM","free":"1","unit":"USD","avg":"7"}]})"
  );
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().positions_.size() == 2);
  CHECK(held.value().positions_[0].average_purchase_price_ == atl::Decimal64::parse("5"));
  CHECK(held.value().positions_[1].average_purchase_price_ == atl::Decimal64());
  for (
    const char* rows :
    {R"([{"asset":"KRW","free":"1"},{"asset":"KRW","free":"1"}])", R"([{"asset":"SHRT","free":"1"}])",
      R"([{"free":"1"}])", R"([{"asset":"AAPL","locked":"1"}])"}
  ) {
    script->add(200, std::string(R"({"rows":)") + rows + "}");
    CHECK(!client->holdings());
  }

  const std::string order = R"("code":"AAPL","lbl":"BUY","ord":"00","tif":"G","st":"done","qty":"5")";
  script->add(200, R"({"rows":[{"id":"1",)" + order + R"(,"amt":"9","status":"R"}]})");
  script->add(200, R"({"rows":[{"id":"1",)" + order + R"(},{"id":"1",)" + order + "}]}");
  const auto day = atl::Date{2026, 3, 2};
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 1);
  CHECK(history.value().orders_[0].status_ == atl::OrderStatus::REJECTED);
  CHECK(history.value().orders_[0].order_amount_ == atl::Decimal64::parse("9"));
  CHECK(!client->order_history(day, day));
}

TEST_CASE("an envelope reads a later code field and may lack its success field", "[forms]") {
  auto script = std::make_shared<Script>();
  strict::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Strict>(script, settings);
  script->add(200, R"({"rc":"1","data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
  script->add(400, R"({"err":7})");
  CHECK(!client->quote(us("AAPL")));
  const auto refused = client->quote(us("AAPL"));
  REQUIRE(!refused);
  CHECK(refused.error().broker_code_ == "7");
  script->add(200, R"({"data":[{"code":"XAAPL","last":"1","cur":"USD"}]})");
  CHECK(client->quote(us("AAPL")));

  auto other = std::make_shared<Script>();
  auto forms = forms_client(other);
  other->add(200, R"({"data":[]})");
  const auto empty = forms->quote(us("AAPL"));
  REQUIRE(!empty);
  CHECK(empty.error().category_ == atl::ErrorCategory::PROTOCOL);
  CHECK(empty.error().message_.find("not what the spec reads") != std::string::npos);

  script->add(200, R"({"rc":"2"})");
  const auto busy = client->place(buy());
  REQUIRE(!busy);
  CHECK(busy.error().category_ == atl::ErrorCategory::RATE_LIMIT);
  CHECK(busy.error().retry_after_ == std::chrono::seconds(4));
  CHECK(busy.error().http_status_ == 0);
}

TEST_CASE("a token refusal keeps its status and code and a read refused by login drops the token", "[forms]") {
  auto script = std::make_shared<Script>();
  auto client = sample_client(script);
  script->token_ = reply(403, R"({"result":"9","error":{"code":"T1"}})");
  const auto refused = client->quote(us("AAPL"));
  REQUIRE(!refused);
  CHECK(!refused.error().reached_broker_);
  CHECK(refused.error().http_status_ == 403);
  CHECK(refused.error().broker_code_ == "T1");
  script->token_ = reply(200, R"({"access_token":"T","expires_in":3600})");
  script->add(401, R"({"result":"9"})");
  script->add(200, R"({"result":"0","data":{"last":"1","at":"2026-03-02T15:00:00Z"}})");
  CHECK(!client->quote(us("AAPL")));
  CHECK(script->sent_.size() == 1);
  CHECK(script->tokens_ == 2);
  REQUIRE(client->quote(us("AAPL")));
  CHECK(script->tokens_ == 3);
  script->add(200, page({}), {{"cont-yn", "Y"}, {"next-key", "K1"}});
  const auto empty = client->working_orders();
  REQUIRE(!empty);
  CHECK(empty.error().broker_code_ == "incomplete_listing");
}

TEST_CASE("a short page ends a carried listing", "[listings]") {
  auto script = std::make_shared<Script>();
  ahead::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Ahead>(script, settings);
  script->add(200, R"({"rows":[{"id":"1","code":"AAPL","lbl":"BUY","qty":"1","at":"1772409600000"}]})");
  const auto day = atl::Date{2026, 3, 2};
  REQUIRE(client->order_history(day, day));
  CHECK(script->sent_.size() == 1);
}

TEST_CASE("replies give sessions venues instrument fields totals and a row's own country", "[forms]") {
  auto script = std::make_shared<Script>();
  words::Config settings;
  settings.login_.key_ = "K";
  auto client = connect<Words>(script, settings);
  const atl::InstrumentId samsung{atl::Country::KR, atl::Venue::COMBINED, "005930"};
  script->add(200, R"({"data":[{"code":"X005930","last":"70000","bid":"69900","ask":"70000","bq":"3","aq":"4"}]})");
  const auto quote = client->quote(samsung);
  REQUIRE(quote);
  REQUIRE(quote.value().top_of_book_);
  CHECK(quote.value().top_of_book_->bid_price_ == atl::Decimal64::parse("69900"));
  CHECK(quote.value().top_of_book_->ask_quantity_ == atl::Decimal64::parse("4"));

  script->add(
    200,
    R"({"result":[{"ticker":"005930","name":"S","en":"Samsung","isin":"KR7005930003","mkt":"STK","kind":"EF","st":"L"}]})"
  );
  script->add(200, R"({"result":[{"ticker":"005930","mkt":"KNX"}]})");
  const auto etf = client->instrument(samsung);
  REQUIRE(etf);
  CHECK(etf.value().english_name_ == "Samsung");
  CHECK(etf.value().isin_ == "KR7005930003");
  CHECK(etf.value().segment_.str() == "KOSPI");
  CHECK(etf.value().type_ == atl::SecurityType::ETF);
  CHECK(etf.value().status_ == atl::InstrumentStatus::ACTIVE);
  CHECK(etf.value().price_rule_.on_tick(atl::Decimal64::parse("70005")) == std::optional<bool>(true));
  const auto other = client->instrument(samsung);
  REQUIRE(other);
  CHECK(other.value().segment_.str() == "KNX");
  CHECK(other.value().type_ == atl::SecurityType::UNKNOWN);

  script->add(
    200,
    R"({"sum":{"p":"1000","m":"1100","l":"100"},"usd":{"p":null,"m":null,"l":null},"rows":[)"
    R"({"asset":"005930","free":"10","avg":"100","rt":"-12.5","ctry":"KR"},)"
    R"({"asset":"AAPL","free":"1","avg":"200","rt":"3","ctry":"US","cur":"USD"}]})"
  );
  const auto held = client->holdings();
  REQUIRE(held);
  REQUIRE(held.value().totals_.size() == 1);
  CHECK(held.value().totals_[0].market_value_ == atl::Decimal64::parse("1100"));
  const auto& kr = held.value().positions_.at(0);
  CHECK(kr.purchase_value_.amount_ == atl::Decimal64::parse("1000"));
  CHECK(kr.unrealized_return_ == atl::Decimal64::parse("-0.125"));
  CHECK(kr.instrument_.venue_ == atl::Venue::COMBINED);
  const auto& us_row = held.value().positions_.at(1);
  CHECK(us_row.instrument_.country_ == atl::Country::US);
  CHECK(us_row.instrument_.venue_ == atl::Venue::UNSPECIFIED);
  CHECK(us_row.purchase_value_.currency_ == atl::Currency::usd());
  script->add(200, R"({"sum":{"p":"1"},"rows":[]})");
  CHECK(!client->holdings());

  script->add(
    200,
    R"({"rows":[{"id":"1","code":"005930","lbl":"BUY","ord":"07","qty":"10","at":"1772409600000","trig":"5",)"
    R"("cx":"1772409700000","fx":"1772409650000","fee":"1.5","tax":"2","amt":"700","done":"10","ctry":"KR"},)"
    R"({"id":"2","code":"005930","lbl":"SELL","ord":"11","qty":"1","at":"1772409600000","amt":"0","done":"0"}]})"
  );
  script->add(200, R"({"rows":[]})");
  const auto day = atl::Date{2026, 3, 2};
  const auto history = client->order_history(day, day);
  REQUIRE(history);
  REQUIRE(history.value().orders_.size() == 2);
  const auto& late = history.value().orders_[0];
  CHECK(late.session_ == atl::OrderSession::AFTER_HOURS_AUCTION);
  CHECK(late.type_ == atl::OrderType::LIMIT);
  CHECK(late.venue_ == atl::Venue::KRX);
  CHECK(late.trigger_price_ == atl::Decimal64::parse("5"));
  CHECK(late.canceled_at_ == std::chrono::system_clock::time_point(std::chrono::milliseconds(1772409700000)));
  CHECK(late.execution_.filled_at_ == std::chrono::system_clock::time_point(std::chrono::milliseconds(1772409650000)));
  CHECK(late.execution_.commission_->amount_ == atl::Decimal64::parse("1.5"));
  CHECK(late.execution_.tax_->currency_ == atl::Currency::krw());
  CHECK(late.execution_.average_filled_price_ == atl::Decimal64::parse("70"));
  CHECK(history.value().orders_[1].session_ == atl::OrderSession::REGULAR);
  CHECK(!history.value().orders_[1].execution_.filled_amount_);
}
