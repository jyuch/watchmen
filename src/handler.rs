use mlua::{Function, Lua, LuaOptions, StdLib};
use std::path::Path;
use tokio::fs;

pub async fn handle(script: impl AsRef<Path>, value: i32) -> anyhow::Result<i32> {
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::default())
        .unwrap(/* This is an embedded Lua runtime, so initialization should never fail */);

    let script = fs::read_to_string(script).await?;
    lua.load(script).exec_async().await?;
    let handle: Function = lua.globals().get("handle")?;

    let converted: i32 = handle.call_async(value).await?;

    Ok(converted)
}
