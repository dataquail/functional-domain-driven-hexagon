/// Declares a write-side group and the handler set it demands.
///
/// ```ignore
/// cqrs::command_group! {
///     pub struct TodoCommandGroup;
///     pub struct TodoCommandHandlers {
///         create_todo: CreateTodoCommand,
///         delete_todo: DeleteTodoCommand,
///     }
/// }
/// ```
#[macro_export]
macro_rules! command_group {
    (
        $(#[$group_meta:meta])*
        $group_vis:vis struct $group:ident;
        $(#[$handlers_meta:meta])*
        $handlers_vis:vis struct $handlers:ident {
            $($field:ident : $message:ty),+ $(,)?
        }
    ) => {
        $crate::__group! {
            $crate::Write;
            $(#[$group_meta])* $group_vis struct $group;
            $(#[$handlers_meta])* $handlers_vis struct $handlers { $($field : $message),+ }
        }
    };
}

/// Declares a read-side group and the handler set it demands. Same shape as [`command_group!`].
#[macro_export]
macro_rules! query_group {
    (
        $(#[$group_meta:meta])*
        $group_vis:vis struct $group:ident;
        $(#[$handlers_meta:meta])*
        $handlers_vis:vis struct $handlers:ident {
            $($field:ident : $message:ty),+ $(,)?
        }
    ) => {
        $crate::__group! {
            $crate::Read;
            $(#[$group_meta])* $group_vis struct $group;
            $(#[$handlers_meta])* $handlers_vis struct $handlers { $($field : $message),+ }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __group {
    (
        $side:ty;
        $(#[$group_meta:meta])* $group_vis:vis struct $group:ident;
        $(#[$handlers_meta:meta])* $handlers_vis:vis struct $handlers:ident {
            $($field:ident : $message:ty),+
        }
    ) => {
        $(#[$group_meta])*
        #[derive(Debug, Clone, Copy, Default)]
        $group_vis struct $group;

        impl $crate::Group for $group {
            type Side = $side;
            const NAME: &'static str = stringify!($group);
            const TAGS: &'static [&'static str] = &[$(<$message as $crate::Message>::TAG),+];
        }

        $(impl $crate::InGroup<$group> for $message {})+

        $(#[$handlers_meta])*
        $handlers_vis struct $handlers {
            $(pub $field: $crate::BoxHandler<$message>),+
        }

        impl $crate::HandlerSet for $handlers {
            type Group = $group;

            fn into_routes(self) -> $crate::Routes {
                let mut routes = $crate::Routes::new();
                $(routes.insert::<$message>(self.$field);)+
                routes
            }
        }
    };
}

/// Narrows a group to some of its messages: the grant a module publishes so a peer can dispatch
/// those and nothing else. Naming a message the parent does not carry does not compile.
///
/// ```ignore
/// cqrs::subset! {
///     pub struct RoleAccessQueries = RoleQueryGroup { FindRoleByUserQuery }
/// }
/// ```
#[macro_export]
macro_rules! subset {
    (
        $(#[$meta:meta])*
        $vis:vis struct $subset:ident = $parent:ty { $($message:ty),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default)]
        $vis struct $subset;

        impl $crate::Group for $subset {
            type Side = <$parent as $crate::Group>::Side;
            const NAME: &'static str = stringify!($subset);
            const TAGS: &'static [&'static str] = &[$(<$message as $crate::Message>::TAG),+];
        }

        impl $crate::SubsetOf<$parent> for $subset {}

        $(impl $crate::InGroup<$subset> for $message
        where
            $message: $crate::InGroup<$parent>,
        {
        })+
    };
}
