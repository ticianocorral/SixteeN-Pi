/* Ponte entre o rc_client (rcheevos) e o Rust (`src/client.rs`).
 *
 * O Rust não espelha as structs do rc_client: tudo que atravessa a fronteira
 * é número ou `const char*`, montado aqui contra os mesmos headers que o
 * rcheevos compila. As chamadas de volta para o Rust (HTTP, eventos, fim de
 * login/carga, log) são as funções `rp_rust_*`, definidas em `client.rs`.
 *
 * A memória do jogo vem do `rc_libretro` (o mesmo mapeamento do RetroArch:
 * RAM do sistema, SRAM etc. em cada console), com os ponteiros que o core
 * libretro devolve para cada `RETRO_MEMORY_*`. Um jogo por vez: as regiões
 * ficam numa global. */
#include "rc_client.h"
#include "rc_api_request.h"
#include "rc_libretro.h"

#include <string.h>

/* --- chamadas de volta para o Rust -------------------------------------- */

void rp_rust_server_call(rc_client_t* client, const char* url, const char* post_data,
                         const char* content_type, void* callback, void* callback_data);
void rp_rust_done(rc_client_t* client, int kind, int result, const char* error_message);
void rp_rust_log(const char* message);

typedef struct rp_event_t {
  int type;
  uint32_t id;
  const char* title;
  const char* description;
  const char* badge;
  uint32_t points;
  /* Tracker, progresso ou placar: o texto pronto ("1:23.45", "50/100"). */
  const char* display;
  /* Placar: o melhor resultado, a nova posição e quantos jogaram. */
  const char* best;
  uint32_t rank;
  uint32_t entries;
  /* Erro do servidor. */
  const char* error;
} rp_event_t;

void rp_rust_event(rc_client_t* client, const rp_event_t* event);

/* --- memória --------------------------------------------------------- */

static rc_libretro_memory_regions_t g_regions;
static int g_regions_ok = 0;
static uint8_t* g_mem_data[4];
static size_t g_mem_size[4];

static void RC_CCONV core_memory_info(uint32_t id, rc_libretro_core_memory_info_t* info) {
  if (id < 4) {
    info->data = g_mem_data[id];
    info->size = g_mem_size[id];
  } else {
    info->data = NULL;
    info->size = 0;
  }
}

/* `data`/`size`: o que o core devolve para RETRO_MEMORY_SAVE_RAM (0), RTC (1),
 * SYSTEM_RAM (2) e VIDEO_RAM (3). Devolve o total de bytes mapeados. */
uint32_t rp_memory_init(uint32_t console_id, uint8_t* const data[4], const size_t size[4]) {
  int i;
  if (g_regions_ok) {
    rc_libretro_memory_destroy(&g_regions);
    g_regions_ok = 0;
  }
  for (i = 0; i < 4; i++) {
    g_mem_data[i] = data[i];
    g_mem_size[i] = size[i];
  }
  memset(&g_regions, 0, sizeof(g_regions));
  if (!rc_libretro_memory_init(&g_regions, NULL, core_memory_info, console_id))
    return 0;
  g_regions_ok = 1;
  return (uint32_t)g_regions.total_size;
}

void rp_memory_destroy(void) {
  if (g_regions_ok) {
    rc_libretro_memory_destroy(&g_regions);
    g_regions_ok = 0;
  }
}

static uint32_t RC_CCONV read_memory(uint32_t address, uint8_t* buffer, uint32_t num_bytes, rc_client_t* client) {
  (void)client;
  if (!g_regions_ok)
    return 0;
  return rc_libretro_memory_read(&g_regions, address, buffer, num_bytes);
}

/* --- opções do core proibidas em hardcore ----------------------------- */

int rp_setting_allowed(const char* library_name, uint32_t console_id, const char* key, const char* value) {
  /* Como o RetroArch: a lista geral do core e a do core naquele console. */
  const rc_disallowed_setting_t* any = rc_libretro_get_disallowed_settings(library_name);
  const rc_disallowed_setting_t* sys = rc_libretro_get_disallowed_settings_for_system(library_name, console_id);
  if (any && !rc_libretro_is_setting_allowed(any, key, value))
    return 0;
  if (sys && !rc_libretro_is_setting_allowed(sys, key, value))
    return 0;
  return 1;
}

int rp_system_allowed(const char* library_name, uint32_t console_id) {
  return rc_libretro_is_system_allowed(library_name, console_id);
}

/* --- servidor ---------------------------------------------------------- */

static void RC_CCONV server_call(const rc_api_request_t* request, rc_client_server_callback_t callback,
                                 void* callback_data, rc_client_t* client) {
  rp_rust_server_call(client, request->url, request->post_data, request->content_type,
                      (void*)callback, callback_data);
}

/* A resposta do HTTP volta por aqui (na thread do jogo). `status` < 0 =
 * falha de rede (o rc_client reenvia o que dá para reenviar). */
void rp_deliver(void* callback, void* callback_data, const char* body, size_t body_len, int status) {
  rc_api_server_response_t resp;
  memset(&resp, 0, sizeof(resp));
  resp.body = body;
  resp.body_length = body_len;
  resp.http_status_code = status < 0 ? RC_API_SERVER_RESPONSE_RETRYABLE_CLIENT_ERROR : status;
  ((rc_client_server_callback_t)callback)(&resp, callback_data);
}

/* --- eventos --------------------------------------------------------------- */

static void RC_CCONV event_handler(const rc_client_event_t* e, rc_client_t* client) {
  rp_event_t out;
  memset(&out, 0, sizeof(out));
  out.type = (int)e->type;
  if (e->achievement) {
    out.id = e->achievement->id;
    out.title = e->achievement->title;
    out.description = e->achievement->description;
    out.badge = e->achievement->badge_name;
    out.points = e->achievement->points;
    out.display = e->achievement->measured_progress;
  }
  if (e->leaderboard) {
    out.id = e->leaderboard->id;
    out.title = e->leaderboard->title;
    out.description = e->leaderboard->description;
    out.display = e->leaderboard->tracker_value;
  }
  if (e->leaderboard_tracker) {
    out.id = e->leaderboard_tracker->id;
    out.display = e->leaderboard_tracker->display;
  }
  if (e->leaderboard_scoreboard) {
    out.display = e->leaderboard_scoreboard->submitted_score;
    out.best = e->leaderboard_scoreboard->best_score;
    out.rank = e->leaderboard_scoreboard->new_rank;
    out.entries = e->leaderboard_scoreboard->num_entries;
  }
  if (e->server_error)
    out.error = e->server_error->error_message;
  rp_rust_event(client, &out);
}

static void RC_CCONV log_message(const char* message, const rc_client_t* client) {
  (void)client;
  rp_rust_log(message);
}

/* --- cliente --------------------------------------------------------------- */

rc_client_t* rp_create(void* userdata) {
  rc_client_t* c = rc_client_create(read_memory, server_call);
  if (!c)
    return NULL;
  rc_client_set_userdata(c, userdata);
  rc_client_set_event_handler(c, event_handler);
  rc_client_enable_logging(c, RC_CLIENT_LOG_LEVEL_INFO, log_message);
  return c;
}

static void RC_CCONV login_done(int result, const char* error_message, rc_client_t* client, void* userdata) {
  (void)userdata;
  rp_rust_done(client, 0, result, error_message);
}

static void RC_CCONV load_done(int result, const char* error_message, rc_client_t* client, void* userdata) {
  (void)userdata;
  rp_rust_done(client, 1, result, error_message);
}

void rp_login_password(rc_client_t* c, const char* user, const char* password) {
  rc_client_begin_login_with_password(c, user, password, login_done, NULL);
}

void rp_login_token(rc_client_t* c, const char* user, const char* token) {
  rc_client_begin_login_with_token(c, user, token, login_done, NULL);
}

void rp_load_game(rc_client_t* c, const char* hash) {
  rc_client_begin_load_game(c, hash, load_done, NULL);
}

typedef struct rp_user_t {
  const char* username;
  const char* display_name;
  const char* token;
  uint32_t score;
  uint32_t score_softcore;
} rp_user_t;

int rp_user(rc_client_t* c, rp_user_t* out) {
  const rc_client_user_t* u = rc_client_get_user_info(c);
  if (!u)
    return 0;
  out->username = u->username;
  out->display_name = u->display_name;
  out->token = u->token;
  out->score = u->score;
  out->score_softcore = u->score_softcore;
  return 1;
}

typedef struct rp_game_t {
  uint32_t id;
  uint32_t console_id;
  const char* title;
  const char* badge;
  uint32_t num_core;
  uint32_t num_unlocked;
  uint32_t points_core;
  uint32_t points_unlocked;
} rp_game_t;

int rp_game(rc_client_t* c, rp_game_t* out) {
  rc_client_user_game_summary_t s;
  const rc_client_game_t* g = rc_client_get_game_info(c);
  if (!g || !g->id)
    return 0;
  out->id = g->id;
  out->console_id = g->console_id;
  out->title = g->title;
  out->badge = g->badge_name;
  memset(&s, 0, sizeof(s));
  rc_client_get_user_game_summary(c, &s);
  out->num_core = s.num_core_achievements;
  out->num_unlocked = s.num_unlocked_achievements;
  out->points_core = s.points_core;
  out->points_unlocked = s.points_unlocked;
  return 1;
}

typedef void (*rp_achievement_cb)(void* ud, uint32_t id, const char* title, const char* description,
                                  const char* badge, uint32_t points, int unlocked, const char* progress);

/* As conquistas oficiais do jogo, na ordem do set. */
void rp_achievements(rc_client_t* c, rp_achievement_cb cb, void* ud) {
  uint32_t b, i;
  rc_client_achievement_list_t* list =
      rc_client_create_achievement_list(c, RC_CLIENT_ACHIEVEMENT_CATEGORY_CORE, RC_CLIENT_ACHIEVEMENT_LIST_GROUPING_LOCK_STATE);
  if (!list)
    return;
  for (b = 0; b < list->num_buckets; b++) {
    const rc_client_achievement_bucket_t* bucket = &list->buckets[b];
    for (i = 0; i < bucket->num_achievements; i++) {
      const rc_client_achievement_t* a = bucket->achievements[i];
      cb(ud, a->id, a->title, a->description, a->badge_name, a->points,
         a->unlocked != RC_CLIENT_ACHIEVEMENT_UNLOCKED_NONE, a->measured_progress);
    }
  }
  rc_client_destroy_achievement_list(list);
}

int rp_has_leaderboards(rc_client_t* c) {
  return rc_client_has_leaderboards(c);
}

size_t rp_rich_presence(rc_client_t* c, char* buffer, size_t size) {
  if (!rc_client_has_rich_presence(c))
    return 0;
  return rc_client_get_rich_presence_message(c, buffer, size);
}

int rp_can_pause(rc_client_t* c, uint32_t* frames_remaining) {
  return rc_client_can_pause(c, frames_remaining);
}

size_t rp_user_agent_clause(rc_client_t* c, char* buffer, size_t size) {
  return rc_client_get_user_agent_clause(c, buffer, size);
}
