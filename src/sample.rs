// use std::marker::PhantomData;

// use pest::iterators::Pair;

// pub struct Foo<T> {
//     marker: PhantomData<T>,
// }

// pub trait Bar {
//     fn baz(pair: &Pair<()>) -> Self;
// }

// impl<T: Bar> Foo<T> {
//     fn from_t(pair: &Pair<()>) -> Self {
//         Self {
//             marker: PhantomData,
//         }
//     }
// }

// pub fn qui<T: Bar>(pair: &Pair<()>) -> Vec<Foo<T>> {
//     pair.into_inner().map(Foo::from_t).collect()
// }
