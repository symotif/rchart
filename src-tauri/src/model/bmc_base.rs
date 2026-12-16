// reuseable low level backend model controller functions
//
// TODO: dead code. Not declared as `mod model` anywhere in main.rs, so this
// doesn't compile into the app (undefined Ctx/Object/Error, typo'd `strc`,
// empty fn bodies). db.rs is the real, wired-in data layer. Either finish
// this abstraction and migrate db.rs onto it, or delete it. See TODO.md.

use super::{fire_model_event, ModelMutateResultData};

pub async fn bmc_get<E>(ctx: Arc<Ctx>, _entity: &'static strc, id: &str)
    -> Result<E> where E: TryFrom<Object, Error = Error>, {
        ctx.get_store().exec_get(&id).await?.try_into()
}

pub async fn bmc_create<D>() -> Result<ModelMutateResultData> where D: Creatable, {}

pub async fn bmc_update<D>() -> Result<ModelMutateResultData> where D: Patchable, {}