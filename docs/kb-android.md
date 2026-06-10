# kb-android — Desarrollo Android

**Fuentes:** developer.android.com, Kotlin docs, Material 3 guidelines

## Reglas clave

1. **Kotlin primero**: Todo nuevo desarrollo en Kotlin. Java solo para mantenimiento.
2. **Jetpack Compose** sobre XML Views. XML solo si el proyecto ya lo usa.
3. **Material 3 (Material You)**: Seguir el sistema de diseño más reciente.
4. **Arquitectura MVVM / MVI**: ViewModel + StateFlow/UiState + Repository pattern.
5. **Inyección de dependencias**: Hilt/Koin. Preferir Hilt (oficial de Google).
6. **Corrutinas**: Toda operación async (red, DB, disco) con corrutinas + Flow.
7. **Navigation Compose**: Un solo NavHost, rutas tipadas.
8. **Permisos**: Solicitar en runtime, nunca en manifest sin `uses-permission-sdk-23`.
9. **ProGuard/R8**: Ofuscar y minificar en release builds.

## Estructura de proyecto recomendada

```
app/
├── src/main/java/com/example/app/
│   ├── MainActivity.kt
│   ├── App.kt                    → Application + Hilt
│   ├── navigation/
│   │   └── NavGraph.kt
│   ├── ui/
│   │   ├── theme/
│   │   │   ├── Theme.kt
│   │   │   ├── Color.kt
│   │   │   └── Type.kt
│   │   ├── screens/
│   │   │   ├── home/
│   │   │   │   ├── HomeScreen.kt
│   │   │   │   └── HomeViewModel.kt
│   │   │   └── detail/
│   │   │       ├── DetailScreen.kt
│   │   │       └── DetailViewModel.kt
│   │   └── components/
│   │       └── CommonComponents.kt
│   ├── data/
│   │   ├── model/
│   │   ├── repository/
│   │   └── remote/
│   │       └── ApiService.kt     → Retrofit
│   └── di/
│       └── Modules.kt            → Hilt modules
```

## Composable básico con Material 3

```kotlin
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    viewModel: HomeViewModel = hiltViewModel(),
    onNavigateToDetail: (String) -> Unit,
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()

    Scaffold(
        topBar = { TopAppBar(title = { Text("Home") }) },
        floatingActionButton = {
            FloatingActionButton(onClick = { viewModel.refresh() }) {
                Icon(Icons.Default.Refresh, contentDescription = "Refresh")
            }
        }
    ) { padding ->
        when (val state = uiState) {
            is UiState.Loading -> Box(
                modifier = Modifier.fillMaxSize().padding(padding),
                contentAlignment = Alignment.Center
            ) { CircularProgressIndicator() }

            is UiState.Success -> LazyColumn(
                modifier = Modifier.padding(padding),
                contentPadding = PaddingValues(16.dp)
            ) {
                items(state.items) { item ->
                    Card(
                        onClick = { onNavigateToDetail(item.id) },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(
                            text = item.title,
                            style = MaterialTheme.typography.titleMedium,
                            modifier = Modifier.padding(16.dp)
                        )
                    }
                }
            }

            is UiState.Error -> ErrorMessage(
                message = state.message,
                onRetry = { viewModel.refresh() }
            )
        }
    }
}
```

## Gradle (Kotlin DSL) con version catalog

```toml
[versions]
kotlin = "2.1.0"
compose-bom = "2025.06.00"
hilt = "2.55"
retrofit = "2.11.0"

[libraries]
compose-bom = { group = "androidx.compose", name = "compose-bom", version.ref = "compose-bom" }
compose-material3 = { group = "androidx.compose.material3", name = "material3" }
compose-navigation = { group = "androidx.navigation", name = "navigation-compose", version = "2.8.0" }
hilt-android = { group = "com.google.dagger", name = "hilt-android", version.ref = "hilt" }
hilt-compiler = { group = "com.google.dagger", name = "hilt-compiler", version.ref = "hilt" }
hilt-navigation-compose = { group = "androidx.hilt", name = "hilt-navigation-compose", version = "1.2.0" }
retrofit = { group = "com.squareup.retrofit2", name = "retrofit", version.ref = "retrofit" }
retrofit-gson = { group = "com.squareup.retrofit2", name = "converter-gson", version.ref = "retrofit" }
```

## Retrofit + Repository

```kotlin
interface ApiService {
    @GET("items")
    suspend fun getItems(): List<ItemDto>
}

class ItemRepository @Inject constructor(
    private val api: ApiService,
    private val db: ItemDao,
) {
    fun getItems(): Flow<List<Item>> = flow {
        emit(db.getAll())               // cached
        val fresh = api.getItems().map { it.toDomain() }
        db.insertAll(fresh)
        emit(fresh)                     // fresh
    }
}
```

## Anti-patrones

- ❌ Contexto estático o `object` que retenga `Context` (memory leak)
- ❌ `lifecycleScope.launch` en Activities/Fragments sin manejar cancelación
- ❌ Llamadas a red en el hilo principal
- ❌ `MutableLiveData` expuesto públicamente — preferir `StateFlow`
- ❌ Strings hardcodeadas en composables — usar `stringResource(R.string.xxx)`
- ❌ `by viewModels()` en Activity sin Hilt — usar `hiltViewModel()`
- ❌ Dependencias circulares en módulos Hilt
