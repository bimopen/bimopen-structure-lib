// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Codes of practice loaded at run time: components for the interface of `structure-norm-module/wit/norm.wit`, that answer the same
//! rules as the compiled ones and go in the same registry. A module sees no file, network, clock or random number, and whatever goes
//! wrong in it is a refusal with its name.

use bimopen_structure_norm_api::{Answer, NORM_API_VERSION, NormDescriptor, NormPlugin, Refusal};
use std::sync::{Mutex, PoisonError};
use wasmtime::component::{self, Component, ComponentExportIndex, ComponentNamedList, InstancePre, Lift, Linker, Lower, TypedFunc};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};

wasmtime::component::bindgen!({ path: "../structure-norm-module/wit", world: "norm" });

use bimopen::structure_norm::types as wit;

mod math;

#[path = "../../structure-norm-module/src/passages.rs"]
#[rustfmt::skip]
mod passages;
#[rustfmt::skip]
mod subjects;
#[path = "../../structure-norm-module/src/to.rs"]
mod to;

use subjects::{Calls, Lists};
use to::To;

const PACKAGE: &str = "bimopen:structure-norm/";
/// Steps that one answer can take: counted, not timed, so that a verification ends the same on every machine.
const FUEL: u64 = 100_000_000;
const MEMORY: usize = 64 << 20;

/// A code of practice that comes from a module.
pub struct LoadedNorm {
    descriptor: NormDescriptor,
    lists: Lists,
    engine: Engine,
    ready: InstancePre<State>,
    /// Instances at rest: each thread that asks takes one, and one that failed does not come back.
    idle: Mutex<Vec<Instance>>,
}

struct State {
    limits: StoreLimits,
}

struct Instance {
    store: Store<State>,
    calls: Calls,
}

impl Instance {
    fn new(engine: &Engine, ready: &InstancePre<State>) -> wasmtime::Result<Self> {
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).trap_on_grow_failure(true).build();
        let mut store = Store::new(engine, State { limits });
        store.limiter(|state| &mut state.limits);
        store.set_fuel(FUEL)?;
        let instance = ready.instantiate(&mut store)?;
        let calls = Calls::find(&mut Exports { instance, store: &mut store })?;
        Ok(Self { store, calls })
    }
}

struct Exports<'a> {
    instance: component::Instance,
    store: &'a mut Store<State>,
}

impl Exports<'_> {
    /// One of the interfaces of this version, `None` when the module leaves it out.
    fn interface(&mut self, name: &str) -> Option<ComponentExportIndex> {
        self.instance.get_export(&mut *self.store, None, &format!("{PACKAGE}{name}@{NORM_API_VERSION}.0.0"))
    }

    fn function<P, R>(&mut self, interface: &ComponentExportIndex, name: &str) -> wasmtime::Result<TypedFunc<P, R>>
    where
        P: ComponentNamedList + Lower,
        R: ComponentNamedList + Lift,
    {
        let found = self.instance.get_export(&mut *self.store, Some(interface), name);
        let found = found.ok_or_else(|| wasmtime::Error::msg(format!("the function {name} is missing")))?;
        self.instance.get_typed_func(&mut *self.store, found)
    }
}

fn call<P, R>(function: &TypedFunc<P, (R,)>, store: &mut Store<State>, params: P) -> wasmtime::Result<R>
where
    P: ComponentNamedList + Lower,
    (R,): ComponentNamedList + Lift,
{
    store.set_fuel(FUEL)?;
    let (answer,) = function.call(&mut *store, params)?;
    function.post_return(store)?;
    Ok(answer)
}

fn read<R>(function: &TypedFunc<(), (R,)>, store: &mut Store<State>) -> wasmtime::Result<R>
where
    (R,): ComponentNamedList + Lift,
{
    call(function, store, ())
}

fn failed(module: &str, error: &wasmtime::Error) -> Refusal {
    Refusal::Failed { module: module.into(), why: error.root_cause().to_string() }
}

impl LoadedNorm {
    /// Loads a component; `name` is what the refusals call it until it says its own.
    pub fn load(name: &str, module: &[u8]) -> Answer<Self> {
        Self::prepare(module).map_err(|error| failed(name, &error))
    }

    fn prepare(module: &[u8]) -> wasmtime::Result<Self> {
        if !module.starts_with(b"\0asm\x0d\0\x01\0") {
            return Err(wasmtime::Error::msg("it is not a WebAssembly component"));
        }
        let engine = Engine::new(Config::new().wasm_component_model(true).consume_fuel(true))?;
        let component = Component::new(&engine, module)?;
        let kind = component.component_type();
        let versions: Vec<String> = kind.exports(&engine).filter_map(|(name, _)| Some(name.strip_prefix(PACKAGE)?.split_once('@')?.1.to_owned())).collect();
        let expected = format!("{NORM_API_VERSION}.0.0");
        match versions.iter().find(|version| **version != expected) {
            Some(other) => return Err(wasmtime::Error::msg(format!("it is written for version {other} of the interface, not {expected}"))),
            None if versions.is_empty() => return Err(wasmtime::Error::msg("it is not a code of practice")),
            None => {}
        }
        let mut linker = Linker::new(&engine);
        // Whatever the module asks for stops it, but for the functions of `math`.
        linker.define_unknown_imports_as_traps(&component)?;
        linker.allow_shadowing(true);
        Norm::add_to_linker(&mut linker, |state| state)?;
        let ready = linker.instantiate_pre(&component)?;
        let mut instance = Instance::new(&engine, &ready)?;
        let descriptor = read(&instance.calls.descriptor, &mut instance.store)?.to();
        let lists = Lists::read(&mut instance)?;
        Ok(Self { descriptor, lists, engine, ready, idle: Mutex::new(vec![instance]) })
    }

    /// How many instances wait for a question: as many as the threads that ever asked together, less those that failed.
    pub fn resting(&self) -> usize {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// The answer of the module, `None` when it leaves the subject out.
    fn ask<P, R, T>(&self, function: impl Fn(&Calls) -> Option<&TypedFunc<P, (Result<R, wit::Refusal>,)>>, params: P) -> Option<Answer<T>>
    where
        P: ComponentNamedList + Lower,
        (Result<R, wit::Refusal>,): ComponentNamedList + Lift,
        R: To<T>,
    {
        let idle = || self.idle.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = idle().pop();
        let instance = taken.map_or_else(|| Instance::new(&self.engine, &self.ready), Ok);
        let mut instance = match instance {
            Ok(instance) => instance,
            Err(error) => return Some(Err(failed(&self.descriptor.name, &error))),
        };
        let Some(function) = function(&instance.calls) else {
            idle().push(instance);
            return None;
        };
        let answer = call(function, &mut instance.store, params);
        Some(match answer {
            Ok(answer) => {
                idle().push(instance);
                answer.to()
            }
            Err(error) => Err(failed(&self.descriptor.name, &error)),
        })
    }
}

impl NormPlugin for LoadedNorm {
    fn descriptor(&self) -> NormDescriptor {
        self.descriptor.clone()
    }
}
